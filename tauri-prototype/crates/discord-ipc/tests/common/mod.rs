#![allow(dead_code)]
//! A scriptable fake Discord: speaks the real wire protocol over an in-memory duplex pipe.

use discord_ipc::auth::{AuthError, BoxFuture, OAuth, TokenStore, Tokens};
use discord_ipc::codec::{encode_json, FrameDecoder, Op};
use discord_ipc::connection::BoxIo;
use discord_ipc::session::{Connector, Deps};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

#[derive(Clone, Debug)]
pub enum Reply {
    Ok(Value),
    Err(i64, String),
    /// Never answers (a wedged Discord).
    Silence,
    /// Answer followed by an event in the *same* write, like a busy Discord does.
    OkThenEvent(Value, String, Value),
}

pub type Handler = Arc<dyn Fn(&str, &Value) -> Reply + Send + Sync>;

pub struct MockHandle {
    pub push: mpsc::UnboundedSender<Vec<u8>>,
    task: JoinHandle<()>,
}

impl Drop for MockHandle {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl MockHandle {
    pub fn push_event(&self, evt: &str, data: Value) {
        let b = encode_json(Op::Frame, &json!({ "cmd": "DISPATCH", "evt": evt, "data": data, "nonce": null }));
        let _ = self.push.send(b);
    }
    pub fn push_raw(&self, bytes: Vec<u8>) {
        let _ = self.push.send(bytes);
    }
}

fn reply_frame(cmd: &str, nonce: &Value, data: &Value) -> Vec<u8> {
    encode_json(Op::Frame, &json!({ "cmd": cmd, "data": data, "evt": null, "nonce": nonce }))
}

pub fn serve<S>(
    io: S,
    handler: Handler,
    seen: Arc<Mutex<Vec<(String, Value)>>>,
    pongs: Arc<AtomicUsize>,
) -> MockHandle
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + 'static,
{
    let (push_tx, mut push_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let task = tokio::spawn(async move {
        let (mut rd, mut wr) = tokio::io::split(io);
        let mut dec = FrameDecoder::new();
        let mut buf = [0u8; 4096];
        loop {
            tokio::select! {
                n = rd.read(&mut buf) => {
                    let n = match n { Ok(0) | Err(_) => return, Ok(n) => n };
                    dec.push(&buf[..n]);
                    while let Ok(Some(f)) = dec.next_frame() {
                        match f.op {
                            Op::Handshake => {
                                let ready = encode_json(Op::Frame, &json!({
                                    "cmd": "DISPATCH", "evt": "READY", "nonce": null,
                                    "data": { "v": 1, "config": {}, "user": { "id": "1", "username": "me" } }
                                }));
                                if wr.write_all(&ready).await.is_err() { return; }
                            }
                            Op::Pong => { pongs.fetch_add(1, Ordering::SeqCst); }
                            Op::Frame => {
                                let v = f.json().unwrap();
                                let cmd = v["cmd"].as_str().unwrap_or("").to_string();
                                let args = v["args"].clone();
                                let nonce = v["nonce"].clone();
                                seen.lock().unwrap().push((cmd.clone(), args.clone()));
                                let out = match handler(&cmd, &args) {
                                    Reply::Ok(d) => reply_frame(&cmd, &nonce, &d),
                                    Reply::Err(code, msg) => encode_json(Op::Frame, &json!({
                                        "cmd": cmd, "evt": "ERROR", "nonce": nonce,
                                        "data": { "code": code, "message": msg }
                                    })),
                                    Reply::Silence => continue,
                                    Reply::OkThenEvent(d, evt, edata) => {
                                        let mut b = reply_frame(&cmd, &nonce, &d);
                                        b.extend(encode_json(Op::Frame, &json!({
                                            "cmd": "DISPATCH", "evt": evt, "data": edata, "nonce": null
                                        })));
                                        b
                                    }
                                };
                                if wr.write_all(&out).await.is_err() { return; }
                            }
                            _ => {}
                        }
                    }
                }
                Some(bytes) = push_rx.recv() => {
                    if wr.write_all(&bytes).await.is_err() { return; }
                }
            }
        }
    });
    MockHandle { push: push_tx, task }
}

/// A raw connection pair for connection-level tests.
pub fn pair(handler: Handler) -> (BoxIo, MockHandle, Arc<Mutex<Vec<(String, Value)>>>, Arc<AtomicUsize>) {
    let (client, server) = duplex(64 * 1024);
    let seen = Arc::new(Mutex::new(vec![]));
    let pongs = Arc::new(AtomicUsize::new(0));
    let h = serve(server, handler, seen.clone(), pongs.clone());
    (Box::new(client), h, seen, pongs)
}

// ── Whole-Discord simulation for session tests ──────────────────────────────

pub struct MemStore(pub Mutex<Option<Tokens>>);
impl MemStore {
    pub fn new(t: Option<Tokens>) -> Arc<Self> {
        Arc::new(MemStore(Mutex::new(t)))
    }
}
impl TokenStore for MemStore {
    fn load(&self) -> Option<Tokens> { self.0.lock().unwrap().clone() }
    fn save(&self, t: &Tokens) { *self.0.lock().unwrap() = Some(t.clone()); }
    fn clear(&self) { *self.0.lock().unwrap() = None; }
}

pub struct FakeOAuth {
    pub exchanges: AtomicUsize,
    pub refreshes: AtomicUsize,
    pub refresh_ok: AtomicBool,
}
impl FakeOAuth {
    pub fn new() -> Arc<Self> {
        Arc::new(FakeOAuth { exchanges: 0.into(), refreshes: 0.into(), refresh_ok: true.into() })
    }
}
impl OAuth for FakeOAuth {
    fn exchange_code(&self, _code: String) -> BoxFuture<'_, Result<Tokens, AuthError>> {
        self.exchanges.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(tokens("good")) })
    }
    fn refresh(&self, _r: String) -> BoxFuture<'_, Result<Tokens, AuthError>> {
        self.refreshes.fetch_add(1, Ordering::SeqCst);
        let ok = self.refresh_ok.load(Ordering::SeqCst);
        Box::pin(async move { if ok { Ok(tokens("good")) } else { Err(AuthError("nope".into())) } })
    }
}

pub fn tokens(access: &str) -> Tokens {
    Tokens {
        access_token: access.into(),
        refresh_token: Some("refresh".into()),
        expires_at: discord_ipc::auth::now_secs() + 3600,
    }
}

pub fn channel_json(id: &str, name: &str, members: &[(&str, &str)]) -> Value {
    json!({
        "id": id, "guild_id": "g1", "name": name, "type": 2,
        "voice_states": members.iter().map(|(uid, uname)| json!({
            "user": { "id": uid, "username": uname }, "nick": null, "mute": false,
            "voice_state": { "mute": false, "deaf": false, "self_mute": false, "self_deaf": false }
        })).collect::<Vec<_>>()
    })
}

pub struct World {
    pub running: AtomicBool,
    pub connects: AtomicUsize,
    pub pongs: Arc<AtomicUsize>,
    pub seen: Arc<Mutex<Vec<(String, Value)>>>,
    pub channel: Mutex<Value>,
    pub accepted_tokens: Mutex<HashSet<String>>,
    pub authorize: Mutex<Reply>,
    pub silent: Mutex<HashSet<String>>,
    servers: Mutex<Vec<MockHandle>>,
}

impl World {
    pub fn new() -> Arc<Self> {
        Arc::new(World {
            running: true.into(),
            connects: 0.into(),
            pongs: Arc::default(),
            seen: Arc::default(),
            channel: Mutex::new(Value::Null),
            accepted_tokens: Mutex::new(["good".to_string()].into()),
            authorize: Mutex::new(Reply::Ok(json!({ "code": "abc" }))),
            silent: Mutex::default(),
            servers: Mutex::default(),
        })
    }

    pub fn count(&self, cmd: &str) -> usize {
        self.seen.lock().unwrap().iter().filter(|(c, _)| c == cmd).count()
    }

    fn handle(&self, cmd: &str, args: &Value) -> Reply {
        if self.silent.lock().unwrap().contains(cmd) {
            return Reply::Silence;
        }
        match cmd {
            "AUTHENTICATE" => {
                let t = args["access_token"].as_str().unwrap_or("");
                if self.accepted_tokens.lock().unwrap().contains(t) {
                    Reply::Ok(json!({ "user": { "id": "1", "username": "me" }, "scopes": ["rpc"] }))
                } else {
                    Reply::Err(4009, "invalid token".into())
                }
            }
            "AUTHORIZE" => self.authorize.lock().unwrap().clone(),
            "SUBSCRIBE" | "UNSUBSCRIBE" => Reply::Ok(json!({})),
            "GET_SELECTED_VOICE_CHANNEL" => Reply::Ok(self.channel.lock().unwrap().clone()),
            "SELECT_VOICE_CHANNEL" => Reply::Ok(Value::Null),
            "GET_GUILDS" => Reply::Ok(json!({ "guilds": [ { "id": "g1", "name": "Guild", "icon_url": null } ] })),
            "GET_CHANNELS" => Reply::Ok(json!({ "channels": [
                { "id": "t1", "name": "text", "type": 0 },
                { "id": "v2", "name": "Second", "type": 2, "position": 2 },
                { "id": "v1", "name": "First", "type": 2, "position": 1 },
            ]})),
            _ => Reply::Err(1000, format!("unknown command {cmd}")),
        }
    }

    pub fn connector(self: &Arc<Self>) -> Connector {
        let world = self.clone();
        Arc::new(move || {
            let world = world.clone();
            Box::pin(async move {
                if !world.running.load(Ordering::SeqCst) {
                    return Err(io::Error::new(io::ErrorKind::NotFound, "discord not running"));
                }
                world.connects.fetch_add(1, Ordering::SeqCst);
                let (client, server) = duplex(64 * 1024);
                let w = world.clone();
                let handler: Handler = Arc::new(move |c, a| w.handle(c, a));
                let h = serve(server, handler, world.seen.clone(), world.pongs.clone());
                world.servers.lock().unwrap().push(h);
                Ok(Box::new(client) as BoxIo)
            })
        })
    }

    pub fn deps(self: &Arc<Self>, store: Arc<MemStore>, oauth: Arc<FakeOAuth>) -> Deps {
        Deps { connector: self.connector(), oauth, store }
    }

    pub fn push_event(&self, evt: &str, data: Value) {
        self.servers.lock().unwrap().last().expect("no live server").push_event(evt, data);
    }

    /// Simulates Discord quitting: the endpoint disappears and live connections drop.
    pub fn quit_discord(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.servers.lock().unwrap().clear();
    }

    pub fn start_discord(&self) {
        self.running.store(true, Ordering::SeqCst);
    }
}
