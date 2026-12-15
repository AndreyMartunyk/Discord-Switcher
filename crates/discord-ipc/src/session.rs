//! The supervisor: keeps a healthy, authenticated connection to Discord alive for as long as
//! the app runs, and publishes what's happening as a [`Snapshot`].
//!
//! ```text
//!  WaitingForDiscord ──connect ok──▶ Connecting ──READY──▶ (AwaitingApproval) ──▶ Ready
//!        ▲                                │                                         │
//!        └──────── closed / error ◀───────┴─────────────────────────────────────────┘
//! ```
//!
//! * Discord not running → we poll the endpoint cheaply (a failed `connect` is a no-op syscall).
//! * Any failure after the endpoint was reachable → exponential back-off, then retry.
//! * A command that times out kicks the supervisor into a fresh connection, so a wedged
//!   connection can never stay "connected" forever.

use crate::auth::{now_secs, BoxFuture, OAuth, TokenStore, Tokens};
use crate::connection::{BoxIo, Connection, Incoming, RpcError};
use crate::model::*;
use serde_json::{json, Value};
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch, Notify};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

/// Events Discord only sends after an explicit per-channel subscription.
const CHANNEL_EVENTS: [&str; 5] = [
    "VOICE_STATE_CREATE",
    "VOICE_STATE_UPDATE",
    "VOICE_STATE_DELETE",
    "SPEAKING_START",
    "SPEAKING_STOP",
];

#[derive(Clone)]
pub struct SessionConfig {
    pub client_id: String,
    pub scopes: Vec<String>,
    /// How often to look for Discord while it isn't running.
    pub poll_interval: Duration,
    pub backoff_min: Duration,
    pub backoff_max: Duration,
    pub request_timeout: Duration,
    pub handshake_timeout: Duration,
    /// How long the user gets to click "Authorize" in Discord.
    pub authorize_timeout: Duration,
}

impl SessionConfig {
    pub fn new(client_id: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            scopes: vec!["rpc".into()],
            poll_interval: Duration::from_secs(3),
            backoff_min: Duration::from_secs(2),
            backoff_max: Duration::from_secs(60),
            request_timeout: Duration::from_secs(5),
            handshake_timeout: Duration::from_secs(5),
            authorize_timeout: Duration::from_secs(120),
        }
    }
}

pub type Connector = Arc<dyn Fn() -> BoxFuture<'static, io::Result<BoxIo>> + Send + Sync>;

pub fn default_connector() -> Connector {
    Arc::new(|| Box::pin(crate::transport::connect()))
}

#[derive(Clone)]
pub struct Deps {
    pub connector: Connector,
    pub oauth: Arc<dyn OAuth>,
    pub store: Arc<dyn TokenStore>,
}

#[derive(Debug, thiserror::Error)]
enum SessionError {
    #[error(transparent)]
    Rpc(#[from] RpcError),
    #[error("authorization failed: {0}")]
    Auth(String),
    #[error("handshake failed: {0}")]
    Handshake(String),
}

// ── Public handle ────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct SessionHandle {
    snapshot: watch::Receiver<Snapshot>,
    conn: watch::Receiver<Option<Arc<Connection>>>,
    kick: Arc<Notify>,
    request_timeout: Duration,
}

impl SessionHandle {
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.borrow().clone()
    }

    /// A receiver that wakes whenever the snapshot changes (changes are coalesced).
    pub fn subscribe(&self) -> watch::Receiver<Snapshot> {
        self.snapshot.clone()
    }

    async fn call(&self, cmd: &str, args: Value) -> Result<Value, RpcError> {
        let conn = self.conn.borrow().clone().ok_or(RpcError::NotConnected)?;
        let res = conn.request(cmd, args, None, self.request_timeout).await;
        if matches!(res, Err(RpcError::Timeout(_))) {
            // A healthy Discord answers in milliseconds. Treat a timeout as a dead connection.
            tracing::warn!("{cmd} timed out; forcing reconnect");
            self.kick.notify_one();
        }
        res
    }

    pub async fn select_voice_channel(&self, channel_id: &str) -> Result<(), RpcError> {
        self.call("SELECT_VOICE_CHANNEL", json!({ "channel_id": channel_id, "force": true }))
            .await
            .map(|_| ())
    }

    pub async fn leave_voice_channel(&self) -> Result<(), RpcError> {
        self.call("SELECT_VOICE_CHANNEL", json!({ "channel_id": null, "force": true }))
            .await
            .map(|_| ())
    }

    pub async fn get_guilds(&self) -> Result<Vec<GuildInfo>, RpcError> {
        let data = self.call("GET_GUILDS", json!({})).await?;
        Ok(data
            .get("guilds")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|g| {
                        Some(GuildInfo {
                            id: g.get("id")?.as_str()?.to_string(),
                            name: g.get("name")?.as_str()?.to_string(),
                            icon_url: g.get("icon_url").and_then(Value::as_str).map(str::to_string),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    pub async fn get_voice_channels(&self, guild_id: &str) -> Result<Vec<VoiceChannelInfo>, RpcError> {
        let data = self.call("GET_CHANNELS", json!({ "guild_id": guild_id })).await?;
        let mut out: Vec<VoiceChannelInfo> = data
            .get("channels")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    // type 2 = GUILD_VOICE
                    .filter(|c| c.get("type").and_then(Value::as_i64) == Some(2))
                    .filter_map(|c| {
                        Some(VoiceChannelInfo {
                            id: c.get("id")?.as_str()?.to_string(),
                            name: c.get("name")?.as_str()?.to_string(),
                            position: c.get("position").and_then(Value::as_i64).unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|c| c.position);
        Ok(out)
    }
}

/// Starts the supervisor on the current tokio runtime.
pub fn spawn(cfg: SessionConfig, deps: Deps) -> (SessionHandle, JoinHandle<()>) {
    let (snap_tx, snap_rx) = watch::channel(Snapshot::default());
    let (conn_tx, conn_rx) = watch::channel(None);
    let kick = Arc::new(Notify::new());

    let handle = SessionHandle {
        snapshot: snap_rx,
        conn: conn_rx,
        kick: kick.clone(),
        request_timeout: cfg.request_timeout,
    };
    let task = tokio::spawn(supervisor(cfg, deps, snap_tx, conn_tx, kick));
    (handle, task)
}

// ── Supervisor ───────────────────────────────────────────────────────────────

struct Backoff {
    min: Duration,
    max: Duration,
    current: Duration,
}

impl Backoff {
    fn new(min: Duration, max: Duration) -> Self {
        Self { min, max, current: min }
    }
    fn next(&mut self) -> Duration {
        let d = self.current;
        self.current = (self.current * 2).min(self.max);
        d
    }
    fn reset(&mut self) {
        self.current = self.min;
    }
}

fn set_link(snap: &watch::Sender<Snapshot>, link: Link) {
    snap.send_if_modified(|s| {
        if s.link == link {
            false
        } else {
            s.link = link;
            true
        }
    });
}

fn clear_connection_state(snap: &watch::Sender<Snapshot>, link: Link) {
    snap.send_modify(|s| {
        s.link = link;
        s.user = None;
        s.channel = None;
        s.participants.clear();
        s.speaking.clear();
    });
}

async fn supervisor(
    cfg: SessionConfig,
    deps: Deps,
    snap: watch::Sender<Snapshot>,
    conn_tx: watch::Sender<Option<Arc<Connection>>>,
    kick: Arc<Notify>,
) {
    let mut backoff = Backoff::new(cfg.backoff_min, cfg.backoff_max);

    loop {
        clear_connection_state(&snap, Link::WaitingForDiscord);

        // Phase 1: wait for Discord to exist. Cheap and silent.
        let io = loop {
            match (deps.connector)().await {
                Ok(io) => break io,
                Err(e) => {
                    tracing::trace!("Discord not reachable: {e}");
                    sleep(cfg.poll_interval).await;
                }
            }
        };

        // A stale kick from a previous connection must not tear down this one.
        let _ = timeout(Duration::ZERO, kick.notified()).await;

        // Phase 2: run one connection until it ends.
        tracing::info!("connected to Discord IPC endpoint");
        let outcome = run_connection(&cfg, &deps, io, &snap, &conn_tx, &kick).await;
        let _ = conn_tx.send(None);

        match outcome {
            Ok(()) => {
                backoff.reset();
                tracing::info!("Discord connection ended; will reconnect");
                sleep(cfg.poll_interval).await;
            }
            Err(e) => {
                let wait = backoff.next();
                tracing::warn!("Discord session failed: {e}; retrying in {wait:?}");
                clear_connection_state(&snap, Link::Error { message: e.to_string() });
                sleep(wait).await;
            }
        }
    }
}

async fn run_connection(
    cfg: &SessionConfig,
    deps: &Deps,
    io: BoxIo,
    snap: &watch::Sender<Snapshot>,
    conn_tx: &watch::Sender<Option<Arc<Connection>>>,
    kick: &Notify,
) -> Result<(), SessionError> {
    set_link(snap, Link::Connecting);
    let (conn, mut rx) = Connection::open(io);
    conn.handshake(&cfg.client_id).await?;

    // Wait for READY.
    let ready = timeout(cfg.handshake_timeout, async {
        while let Some(incoming) = rx.recv().await {
            match incoming {
                Incoming::Event { evt, .. } if evt == "READY" => return Ok(()),
                Incoming::Closed { reason } => return Err(SessionError::Handshake(reason)),
                _ => {}
            }
        }
        Err(SessionError::Handshake("connection dropped".into()))
    })
    .await;
    match ready {
        Ok(r) => r?,
        Err(_) => return Err(SessionError::Handshake("timed out waiting for READY".into())),
    }

    let user = authenticate(cfg, deps, &conn, snap).await?;
    snap.send_modify(|s| {
        s.link = Link::Ready;
        s.user = user;
    });

    // Publish the connection only once it's authenticated, so commands can't race the login.
    let _ = conn_tx.send(Some(conn.clone()));
    event_loop(cfg, &conn, &mut rx, snap, kick).await
}

// ── Authentication ───────────────────────────────────────────────────────────

async fn authenticate_with(
    cfg: &SessionConfig,
    conn: &Connection,
    access_token: &str,
) -> Result<Value, RpcError> {
    conn.request(
        "AUTHENTICATE",
        json!({ "access_token": access_token }),
        None,
        cfg.request_timeout,
    )
    .await
}

async fn refresh_tokens(deps: &Deps, old: &Tokens) -> Option<Tokens> {
    let refresh = old.refresh_token.clone()?;
    match deps.oauth.refresh(refresh).await {
        Ok(new) => {
            deps.store.save(&new);
            tracing::info!("access token refreshed");
            Some(new)
        }
        Err(e) => {
            tracing::warn!("token refresh failed: {e}");
            None
        }
    }
}

async fn authenticate(
    cfg: &SessionConfig,
    deps: &Deps,
    conn: &Connection,
    snap: &watch::Sender<Snapshot>,
) -> Result<Option<User>, SessionError> {
    // 1. Stored credentials: no dialog for the user.
    if let Some(mut tokens) = deps.store.load() {
        let mut usable = true;
        if tokens.is_expired(now_secs(), 300) {
            match refresh_tokens(deps, &tokens).await {
                Some(t) => tokens = t,
                None => usable = false,
            }
        }

        if usable {
            match authenticate_with(cfg, conn, &tokens.access_token).await {
                Ok(data) => return Ok(parse_user(&data)),
                // Discord *rejected* the token: try the refresh token once, else start over.
                Err(RpcError::Discord { .. }) => {
                    if let Some(t) = refresh_tokens(deps, &tokens).await {
                        match authenticate_with(cfg, conn, &t.access_token).await {
                            Ok(data) => return Ok(parse_user(&data)),
                            Err(RpcError::Discord { .. }) => {}
                            Err(e) => return Err(e.into()),
                        }
                    }
                }
                // Transport trouble says nothing about the token: keep it, retry later.
                Err(e) => return Err(e.into()),
            }
        }
        deps.store.clear();
    }

    // 2. Full authorization (consent dialog inside Discord).
    set_link(snap, Link::AwaitingApproval);
    let data = conn
        .request(
            "AUTHORIZE",
            json!({ "client_id": cfg.client_id, "scopes": cfg.scopes }),
            None,
            cfg.authorize_timeout,
        )
        .await
        .map_err(|e| match e {
            RpcError::Timeout(_) => SessionError::Auth("authorization was not confirmed in Discord in time".into()),
            RpcError::Discord { code, message } => SessionError::Auth(format!("{message} (code {code})")),
            other => SessionError::Rpc(other),
        })?;
    let code = data
        .get("code")
        .and_then(Value::as_str)
        .ok_or_else(|| SessionError::Auth("Discord returned no authorization code".into()))?
        .to_string();

    set_link(snap, Link::Connecting);
    let tokens = deps
        .oauth
        .exchange_code(code)
        .await
        .map_err(|e| SessionError::Auth(e.to_string()))?;
    deps.store.save(&tokens);

    let data = authenticate_with(cfg, conn, &tokens.access_token).await?;
    Ok(parse_user(&data))
}

// ── Steady state ─────────────────────────────────────────────────────────────

async fn event_loop(
    cfg: &SessionConfig,
    conn: &Arc<Connection>,
    rx: &mut mpsc::UnboundedReceiver<Incoming>,
    snap: &watch::Sender<Snapshot>,
    kick: &Notify,
) -> Result<(), SessionError> {
    conn.request("SUBSCRIBE", json!({}), Some("VOICE_CHANNEL_SELECT"), cfg.request_timeout)
        .await?;

    let mut subscribed: Option<String> = None;
    sync_channel(cfg, conn, snap, &mut subscribed, None).await?;

    loop {
        tokio::select! {
            _ = kick.notified() => {
                tracing::info!("reconnect requested");
                return Ok(());
            }
            incoming = rx.recv() => match incoming {
                None => return Ok(()),
                Some(Incoming::Closed { reason }) => {
                    tracing::info!("connection closed: {reason}");
                    return Ok(());
                }
                Some(Incoming::Event { evt, data }) => {
                    handle_event(cfg, conn, snap, &mut subscribed, &evt, &data).await?;
                }
            }
        }
    }
}

async fn handle_event(
    cfg: &SessionConfig,
    conn: &Arc<Connection>,
    snap: &watch::Sender<Snapshot>,
    subscribed: &mut Option<String>,
    evt: &str,
    data: &Value,
) -> Result<(), SessionError> {
    match evt {
        "VOICE_CHANNEL_SELECT" => {
            let id = data.get("channel_id").and_then(Value::as_str).map(str::to_string);
            sync_channel(cfg, conn, snap, subscribed, Some(id)).await?;
        }
        "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
            if let Some(fields) = data.get("voice_state").and_then(Value::as_object) {
                tracing::info!("{evt} voice_state fields: {:?}", fields.keys().collect::<Vec<_>>());
            }
            if let Some(p) = parse_participant(data) {
                snap.send_modify(|s| match s.participants.iter_mut().find(|x| x.id == p.id) {
                    Some(existing) => *existing = p,
                    None => s.participants.push(p),
                });
            }
        }
        "VOICE_STATE_DELETE" => {
            if let Some(id) = data.pointer("/user/id").and_then(Value::as_str) {
                snap.send_modify(|s| {
                    s.participants.retain(|p| p.id != id);
                    s.speaking.retain(|u| u != id);
                });
            }
        }
        "SPEAKING_START" => {
            if let Some(id) = data.get("user_id").and_then(Value::as_str) {
                snap.send_if_modified(|s| {
                    if s.speaking.iter().any(|u| u == id) {
                        false
                    } else {
                        s.speaking.push(id.to_string());
                        true
                    }
                });
            }
        }
        "SPEAKING_STOP" => {
            if let Some(id) = data.get("user_id").and_then(Value::as_str) {
                snap.send_if_modified(|s| {
                    let before = s.speaking.len();
                    s.speaking.retain(|u| u != id);
                    s.speaking.len() != before
                });
            }
        }
        other => tracing::trace!("ignoring event {other}"),
    }
    Ok(())
}

/// Brings the snapshot (and our per-channel subscriptions) in line with the channel the user is in.
///
/// `target`: `Some(Some(id))` = we were told the new channel, `Some(None)` = told we left,
/// `None` = unknown, ask Discord.
async fn sync_channel(
    cfg: &SessionConfig,
    conn: &Arc<Connection>,
    snap: &watch::Sender<Snapshot>,
    subscribed: &mut Option<String>,
    target: Option<Option<String>>,
) -> Result<(), SessionError> {
    let t = cfg.request_timeout;

    if let Some(old) = subscribed.take() {
        for evt in CHANNEL_EVENTS {
            // Best effort: the channel may already be gone.
            let _ = conn.request("UNSUBSCRIBE", json!({ "channel_id": old }), Some(evt), t).await;
        }
    }

    let id = match target {
        Some(id) => id,
        None => {
            let data = conn.request("GET_SELECTED_VOICE_CHANNEL", json!({}), None, t).await?;
            data.get("id").and_then(Value::as_str).map(str::to_string)
        }
    };

    let Some(id) = id else {
        snap.send_modify(|s| {
            s.channel = None;
            s.participants.clear();
            s.speaking.clear();
        });
        return Ok(());
    };

    // Subscribe *before* fetching the member list: anything that changes in between is delivered
    // as an event after this call returns and is applied on top (upserts are idempotent).
    for evt in CHANNEL_EVENTS {
        if let Err(e) = conn.request("SUBSCRIBE", json!({ "channel_id": id }), Some(evt), t).await {
            // Participants are a nice-to-have; channel switching must not depend on them.
            tracing::warn!("subscribe {evt} failed: {e}");
        }
    }
    *subscribed = Some(id);

    let data = conn.request("GET_SELECTED_VOICE_CHANNEL", json!({}), None, t).await?;
    log_voice_state_keys(&data);
    match parse_channel(&data) {
        Some((info, participants)) => snap.send_modify(|s| {
            s.channel = Some(info);
            s.participants = participants;
            s.speaking.clear();
        }),
        None => snap.send_modify(|s| {
            s.channel = None;
            s.participants.clear();
            s.speaking.clear();
        }),
    }
    Ok(())
}

/// Logs which fields Discord puts in `voice_state` (names only, no user data). Discord's RPC is
/// partly undocumented, so this is how to check whether e.g. `self_stream` is really sent.
fn log_voice_state_keys(channel: &Value) {
    let mut keys: Vec<&str> = channel
        .get("voice_states")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|vs| vs.get("voice_state").and_then(Value::as_object))
        .flat_map(|o| o.keys().map(String::as_str))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    tracing::info!("voice_state fields seen: {keys:?}");
}
