//! The Gateway watcher against a fake Gateway speaking the real WebSocket protocol on localhost.

use discord_ipc::gateway::{spawn, GatewayConfig};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

type Ws = WebSocketStream<TcpStream>;

async fn server() -> (TcpListener, GatewayConfig) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut cfg = GatewayConfig::new("secret-token");
    cfg.url = format!("ws://{}/", l.local_addr().unwrap());
    cfg.backoff_min = Duration::from_millis(30);
    cfg.backoff_max = Duration::from_millis(60);
    (l, cfg)
}

fn j(v: Value) -> Message {
    Message::Text(v.to_string().into())
}

/// Accepts a connection, says Hello, and returns the client's Identify payload.
async fn handshake(l: &TcpListener) -> (Ws, Value) {
    let (tcp, _) = timeout(Duration::from_secs(5), l.accept()).await.expect("client connects").unwrap();
    let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
    ws.send(j(json!({ "op": 10, "d": { "heartbeat_interval": 45000 } }))).await.unwrap();
    loop {
        match timeout(Duration::from_secs(5), ws.next()).await.expect("identify arrives").unwrap().unwrap() {
            Message::Text(t) => {
                let v: Value = serde_json::from_str(t.as_str()).unwrap();
                if v["op"] == 2 {
                    return (ws, v);
                }
            }
            _ => {}
        }
    }
}

async fn expect(rx: &mut watch::Receiver<BTreeSet<String>>, want: &[&str]) {
    let want: BTreeSet<String> = want.iter().map(|s| s.to_string()).collect();
    timeout(Duration::from_secs(5), async {
        loop {
            if *rx.borrow_and_update() == want {
                return;
            }
            rx.changed().await.unwrap();
        }
    })
    .await
    .unwrap_or_else(|_| panic!("never reached {want:?}, stuck at {:?}", *rx.borrow()));
}

#[tokio::test]
async fn tracks_streams_and_reconnects_without_stale_state() {
    let (l, cfg) = server().await;
    let (mut rx, task) = spawn(cfg);

    let (mut ws, identify) = handshake(&l).await;
    assert_eq!(identify["d"]["token"], "secret-token");
    assert_eq!(identify["d"]["intents"], 1 | 128, "only GUILDS | GUILD_VOICE_STATES");

    ws.send(j(json!({ "op": 0, "s": 1, "t": "GUILD_CREATE", "d": { "voice_states": [
        { "user_id": "10", "channel_id": "5", "self_stream": true },
        { "user_id": "11", "channel_id": "5" },
    ]}}))).await.unwrap();
    expect(&mut rx, &["10"]).await;

    ws.send(j(json!({ "op": 0, "s": 2, "t": "VOICE_STATE_UPDATE",
        "d": { "user_id": "11", "channel_id": "5", "self_stream": true } }))).await.unwrap();
    expect(&mut rx, &["10", "11"]).await;

    ws.send(j(json!({ "op": 0, "s": 3, "t": "VOICE_STATE_UPDATE",
        "d": { "user_id": "10", "channel_id": "5", "self_stream": false } }))).await.unwrap();
    expect(&mut rx, &["11"]).await;

    // Connection dies: nothing stale may stay on screen, and the watcher comes back by itself.
    drop(ws);
    expect(&mut rx, &[]).await;
    let (mut ws2, identify2) = handshake(&l).await;
    assert_eq!(identify2["op"], 2, "fresh identify after a reconnect");
    ws2.send(j(json!({ "op": 0, "s": 1, "t": "GUILD_CREATE", "d": { "voice_states": [
        { "user_id": "12", "channel_id": "6", "self_stream": true } ]}}))).await.unwrap();
    expect(&mut rx, &["12"]).await;

    task.abort();
}

#[tokio::test]
async fn op7_reconnect_request_triggers_a_new_connection() {
    let (l, cfg) = server().await;
    let (_rx, task) = spawn(cfg);
    let (mut ws, _) = handshake(&l).await;
    ws.send(j(json!({ "op": 7, "d": null }))).await.unwrap();
    let (_ws2, identify) = handshake(&l).await;
    assert_eq!(identify["op"], 2);
    task.abort();
}

#[tokio::test]
async fn bad_token_stops_the_watcher_for_good() {
    let (l, cfg) = server().await;
    let (_rx, task) = spawn(cfg);
    let (mut ws, _) = handshake(&l).await;
    ws.send(Message::Close(Some(CloseFrame { code: CloseCode::Library(4004), reason: "Authentication failed".into() })))
        .await
        .unwrap();
    timeout(Duration::from_secs(5), task).await.expect("task ends instead of retrying forever").unwrap();
}

#[tokio::test]
async fn unreachable_gateway_just_keeps_retrying() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut cfg = GatewayConfig::new("t");
    cfg.url = format!("ws://{}/", l.local_addr().unwrap());
    cfg.backoff_min = Duration::from_millis(20);
    cfg.backoff_max = Duration::from_millis(40);
    drop(l); // nothing listens any more
    let (_rx, task) = spawn(cfg);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!task.is_finished(), "a down network is not fatal");
    task.abort();
}
