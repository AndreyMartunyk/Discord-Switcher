//! Who is sharing their screen right now, from Discord's *Gateway* (not the local RPC).
//!
//! The local RPC's `voice_state` has no stream flag (verified from real logs: it only carries
//! `deaf`, `mute`, `self_deaf`, `self_mute`, `suppress`), but the Gateway's voice states have
//! `self_stream`. A bot that sits in the server receives them. The bot needs no permissions beyond
//! seeing the voice channels, and only the non-privileged `GUILDS` and `GUILD_VOICE_STATES`
//! intents.
//!
//! The connection is deliberately minimal: identify, heartbeat, read dispatches, and on *any*
//! problem start over with a fresh identify (Discord re-sends every guild's voice states in
//! `GUILD_CREATE`, so there is nothing to resume).

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{interval_at, sleep, Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::Message;

pub const DEFAULT_URL: &str = "wss://gateway.discord.gg/?v=10&encoding=json";

/// `GUILDS` (1 << 0) | `GUILD_VOICE_STATES` (1 << 7). Neither is a privileged intent.
const INTENTS: u64 = (1 << 0) | (1 << 7);

/// Close codes after which retrying cannot help (bad token, bad/forbidden intents, ...).
const FATAL_CLOSE_CODES: [u16; 6] = [4004, 4010, 4011, 4012, 4013, 4014];

/// The set of users with `self_stream` set, built from `GUILD_CREATE` and `VOICE_STATE_UPDATE`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StreamTracker {
    streaming: BTreeSet<String>,
}

impl StreamTracker {
    pub fn streaming(&self) -> &BTreeSet<String> {
        &self.streaming
    }

    pub fn clear(&mut self) -> bool {
        let changed = !self.streaming.is_empty();
        self.streaming.clear();
        changed
    }

    /// Applies one dispatch (`t` = event name, `d` = payload). Returns whether the set changed.
    pub fn apply(&mut self, t: &str, d: &Value) -> bool {
        match t {
            "GUILD_CREATE" => {
                let mut changed = false;
                for vs in d.get("voice_states").and_then(Value::as_array).into_iter().flatten() {
                    changed |= self.apply_voice_state(vs);
                }
                changed
            }
            "VOICE_STATE_UPDATE" => self.apply_voice_state(d),
            _ => false,
        }
    }

    fn apply_voice_state(&mut self, vs: &Value) -> bool {
        let Some(user) = vs.get("user_id").and_then(Value::as_str) else { return false };
        // `channel_id: null` = the user left voice; `self_stream` may be absent in GUILD_CREATE.
        let in_voice = vs.get("channel_id").map_or(false, |c| !c.is_null());
        let streaming = in_voice && vs.get("self_stream").and_then(Value::as_bool).unwrap_or(false);
        if streaming {
            self.streaming.insert(user.to_string())
        } else {
            self.streaming.remove(user)
        }
    }
}

#[derive(Clone)]
pub struct GatewayConfig {
    pub token: String,
    pub url: String,
    pub backoff_min: Duration,
    pub backoff_max: Duration,
}

impl GatewayConfig {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            url: DEFAULT_URL.into(),
            backoff_min: Duration::from_secs(2),
            backoff_max: Duration::from_secs(60),
        }
    }
}

enum Ended {
    /// Reconnect after the usual back-off.
    Retry(String),
    /// Retrying is pointless (see [`FATAL_CLOSE_CODES`]).
    Fatal(String),
}

/// Starts the watcher on the current tokio runtime. The receiver always holds the *current* set
/// of streaming user ids (empty while disconnected, so nothing stale is shown).
pub fn spawn(cfg: GatewayConfig) -> (watch::Receiver<BTreeSet<String>>, JoinHandle<()>) {
    let (tx, rx) = watch::channel(BTreeSet::new());
    let task = tokio::spawn(async move {
        let mut backoff = cfg.backoff_min;
        loop {
            let mut tracker = StreamTracker::default();
            let started = Instant::now();
            let outcome = run_once(&cfg, &mut tracker, &tx).await;
            tx.send_if_modified(|s| {
                let changed = !s.is_empty();
                s.clear();
                changed
            });
            match outcome {
                Ended::Fatal(why) => {
                    tracing::error!("stream indicator disabled: {why}");
                    return;
                }
                Ended::Retry(why) => {
                    // A connection that lived a while was healthy; start the back-off over.
                    if started.elapsed() > Duration::from_secs(60) {
                        backoff = cfg.backoff_min;
                    }
                    tracing::warn!("gateway connection ended ({why}); retrying in {backoff:?}");
                    sleep(backoff).await;
                    backoff = (backoff * 2).min(cfg.backoff_max);
                }
            }
        }
    });
    (rx, task)
}

fn publish(tx: &watch::Sender<BTreeSet<String>>, tracker: &StreamTracker) {
    tx.send_if_modified(|s| {
        if s == tracker.streaming() {
            false
        } else {
            *s = tracker.streaming().clone();
            true
        }
    });
}

async fn run_once(cfg: &GatewayConfig, tracker: &mut StreamTracker, tx: &watch::Sender<BTreeSet<String>>) -> Ended {
    let (mut ws, _) = match tokio_tungstenite::connect_async(cfg.url.as_str()).await {
        Ok(ok) => ok,
        Err(e) => return Ended::Retry(format!("connect: {e}")),
    };

    let mut seq: Option<u64> = None;
    let mut heartbeat = None;
    let mut acked = true;

    loop {
        // The heartbeat timer only exists after Hello told us the interval.
        let tick = async {
            match heartbeat.as_mut() {
                Some(i) => {
                    let i: &mut tokio::time::Interval = i;
                    i.tick().await;
                }
                None => std::future::pending::<()>().await,
            }
        };

        tokio::select! {
            _ = tick => {
                if !acked {
                    return Ended::Retry("heartbeat was not acknowledged".into());
                }
                acked = false;
                if let Err(e) = ws.send(text(json!({ "op": 1, "d": seq }))).await {
                    return Ended::Retry(format!("send: {e}"));
                }
            }
            msg = ws.next() => {
                let msg = match msg {
                    None => return Ended::Retry("stream ended".into()),
                    Some(Err(e)) => return Ended::Retry(format!("read: {e}")),
                    Some(Ok(m)) => m,
                };
                let payload: Value = match msg {
                    Message::Text(t) => match serde_json::from_str(t.as_str()) {
                        Ok(v) => v,
                        Err(_) => continue,
                    },
                    Message::Close(frame) => {
                        let code = frame.as_ref().map(|f| u16::from(f.code));
                        let why = format!("closed by Discord ({code:?})");
                        return match code {
                            Some(c) if FATAL_CLOSE_CODES.contains(&c) => Ended::Fatal(why),
                            _ => Ended::Retry(why),
                        };
                    }
                    _ => continue, // ping/pong/binary are handled by the library or irrelevant
                };

                if let Some(s) = payload.get("s").and_then(Value::as_u64) {
                    seq = Some(s);
                }
                match payload.get("op").and_then(Value::as_u64) {
                    // Hello: start heartbeating, then identify.
                    Some(10) => {
                        let ms = payload.pointer("/d/heartbeat_interval").and_then(Value::as_u64).unwrap_or(41_250);
                        let every = Duration::from_millis(ms.max(1000));
                        // First beat after half an interval (Discord asks for a jittered first one).
                        let mut i = interval_at(Instant::now() + every / 2, every);
                        i.set_missed_tick_behavior(MissedTickBehavior::Delay);
                        heartbeat = Some(i);
                        let identify = json!({ "op": 2, "d": {
                            "token": cfg.token,
                            "intents": INTENTS,
                            "properties": { "os": std::env::consts::OS, "browser": "gp-discord", "device": "gp-discord" },
                        }});
                        if let Err(e) = ws.send(text(identify)).await {
                            return Ended::Retry(format!("send: {e}"));
                        }
                    }
                    Some(11) => acked = true,
                    // The server asks for an immediate heartbeat.
                    Some(1) => {
                        if let Err(e) = ws.send(text(json!({ "op": 1, "d": seq }))).await {
                            return Ended::Retry(format!("send: {e}"));
                        }
                    }
                    Some(7) => return Ended::Retry("Discord asked to reconnect".into()),
                    Some(9) => return Ended::Retry("session invalidated".into()),
                    Some(0) => {
                        let t = payload.get("t").and_then(Value::as_str).unwrap_or("");
                        if t == "READY" {
                            tracing::info!("gateway ready; watching voice states for screen shares");
                        }
                        if let Some(d) = payload.get("d") {
                            if tracker.apply(t, d) {
                                publish(tx, tracker);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn text(v: Value) -> Message {
    Message::Text(v.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guild_create_seeds_the_set() {
        let mut t = StreamTracker::default();
        let d = json!({ "voice_states": [
            { "user_id": "1", "channel_id": "9", "self_stream": true },
            { "user_id": "2", "channel_id": "9" },
            { "user_id": "3", "channel_id": "9", "self_stream": false },
        ]});
        assert!(t.apply("GUILD_CREATE", &d));
        assert_eq!(t.streaming().iter().collect::<Vec<_>>(), ["1"]);
    }

    #[test]
    fn start_stop_and_leave_are_tracked() {
        let mut t = StreamTracker::default();
        let on = json!({ "user_id": "1", "channel_id": "9", "self_stream": true });
        assert!(t.apply("VOICE_STATE_UPDATE", &on));
        assert!(!t.apply("VOICE_STATE_UPDATE", &on), "repeat is not a change");

        let off = json!({ "user_id": "1", "channel_id": "9", "self_stream": false });
        assert!(t.apply("VOICE_STATE_UPDATE", &off));
        assert!(t.streaming().is_empty());

        t.apply("VOICE_STATE_UPDATE", &on);
        let left = json!({ "user_id": "1", "channel_id": null, "self_stream": true });
        assert!(t.apply("VOICE_STATE_UPDATE", &left), "leaving voice ends the stream");
        assert!(t.streaming().is_empty());
    }

    #[test]
    fn junk_and_other_events_are_ignored() {
        let mut t = StreamTracker::default();
        assert!(!t.apply("MESSAGE_CREATE", &json!({ "user_id": "1", "channel_id": "9", "self_stream": true })));
        assert!(!t.apply("VOICE_STATE_UPDATE", &json!({ "channel_id": "9", "self_stream": true })));
        assert!(t.streaming().is_empty());
    }
}
