mod common;
use common::*;
use discord_ipc::codec::{encode, Op};
use discord_ipc::connection::{Connection, Incoming, RpcError};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const T: Duration = Duration::from_secs(5);

fn ok_handler() -> Handler {
    Arc::new(|cmd, _| Reply::Ok(json!({ "echo": cmd })))
}

#[tokio::test]
async fn request_response_roundtrip() {
    let (io, _srv, seen, _) = pair(ok_handler());
    let (conn, _rx) = Connection::open(io);
    let data = conn.request("PING_ME", json!({"a": 1}), None, T).await.unwrap();
    assert_eq!(data["echo"], "PING_ME");
    assert_eq!(seen.lock().unwrap()[0].1, json!({"a": 1}));
}

#[tokio::test]
async fn response_and_event_in_one_read_are_both_delivered() {
    // The exact situation in which the npm `discord-rpc` loses the second frame and the
    // request then hangs forever.
    let handler: Handler = Arc::new(|_, _| {
        Reply::OkThenEvent(json!({"ok": true}), "VOICE_CHANNEL_SELECT".into(), json!({"channel_id": "9"}))
    });
    let (io, _srv, _, _) = pair(handler);
    let (conn, mut rx) = Connection::open(io);

    let data = conn.request("X", json!({}), None, T).await.unwrap();
    assert_eq!(data["ok"], true);

    match rx.recv().await.unwrap() {
        Incoming::Event { evt, data } => {
            assert_eq!(evt, "VOICE_CHANNEL_SELECT");
            assert_eq!(data["channel_id"], "9");
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn unanswered_request_times_out_and_connection_stays_usable() {
    let handler: Handler = Arc::new(|cmd, _| {
        if cmd == "HANG" { Reply::Silence } else { Reply::Ok(json!(cmd)) }
    });
    let (io, _srv, _, _) = pair(handler);
    let (conn, _rx) = Connection::open(io);

    let err = conn.request("HANG", json!({}), None, Duration::from_secs(2)).await.unwrap_err();
    assert!(matches!(err, RpcError::Timeout(_)), "{err:?}");

    // Still fine afterwards.
    assert_eq!(conn.request("OK", json!({}), None, T).await.unwrap(), json!("OK"));
}

#[tokio::test(start_paused = true)]
async fn closing_fails_inflight_requests_immediately() {
    let handler: Handler = Arc::new(|_, _| Reply::Silence);
    let (io, srv, _, _) = pair(handler);
    let (conn, mut rx) = Connection::open(io);

    let c2 = conn.clone();
    let inflight = tokio::spawn(async move { c2.request("HANG", json!({}), None, Duration::from_secs(3600)).await });
    tokio::task::yield_now().await;

    drop(srv); // Discord goes away

    let res = tokio::time::timeout(Duration::from_secs(1), inflight).await.expect("must not wait for the 1h timeout");
    assert!(matches!(res.unwrap(), Err(RpcError::Closed)));
    assert!(matches!(rx.recv().await, Some(Incoming::Closed { .. })));
    assert!(conn.is_closed());
    assert!(matches!(conn.request("X", json!({}), None, T).await, Err(RpcError::Closed)));
}

#[tokio::test]
async fn discord_error_replies_become_errors() {
    let handler: Handler = Arc::new(|_, _| Reply::Err(4000, "Invalid scope".into()));
    let (io, _srv, _, _) = pair(handler);
    let (conn, _rx) = Connection::open(io);
    match conn.request("AUTHORIZE", json!({}), None, T).await {
        Err(RpcError::Discord { code, message }) => {
            assert_eq!(code, 4000);
            assert_eq!(message, "Invalid scope");
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn pings_are_answered_with_pongs() {
    let (io, srv, _, pongs) = pair(ok_handler());
    let (_conn, _rx) = Connection::open(io);
    srv.push_raw(encode(Op::Ping, br#""keepalive""#));
    for _ in 0..50 {
        if pongs.load(Ordering::SeqCst) > 0 { return; }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no PONG received");
}

#[tokio::test]
async fn one_garbage_frame_does_not_kill_the_connection() {
    let (io, srv, _, _) = pair(ok_handler());
    let (conn, _rx) = Connection::open(io);
    srv.push_raw(encode(Op::Frame, b"{ this is not json"));
    let data: Value = conn.request("AFTER", json!({}), None, T).await.unwrap();
    assert_eq!(data["echo"], "AFTER");
}

#[tokio::test]
async fn corrupt_stream_closes_the_connection_cleanly() {
    let (io, srv, _, _) = pair(ok_handler());
    let (conn, mut rx) = Connection::open(io);
    srv.push_raw(vec![0xFF; 16]); // not a valid header
    assert!(matches!(rx.recv().await, Some(Incoming::Closed { .. })));
    assert!(conn.is_closed());
}
