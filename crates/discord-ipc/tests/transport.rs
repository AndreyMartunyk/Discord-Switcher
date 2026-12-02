//! Exercises the *real* OS transport (Unix socket here, named pipe on Windows) end to end:
//! `transport::connect` → `Connection` → handshake → request/response.

mod common;
use common::*;
use discord_ipc::connection::{Connection, Incoming};
use discord_ipc::transport::{self, PATH_OVERRIDE_ENV};
use serde_json::json;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use std::time::Duration;

async fn talk_over_transport() {
    let (conn, mut rx) = Connection::open(transport::connect().await.expect("connect to fake Discord"));
    conn.handshake("client").await.unwrap();
    match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.unwrap().unwrap() {
        Incoming::Event { evt, .. } => assert_eq!(evt, "READY"),
        other => panic!("unexpected {other:?}"),
    }
    let data = conn.request("HELLO", json!({}), None, Duration::from_secs(5)).await.unwrap();
    assert_eq!(data["echo"], "HELLO");
}

fn echo() -> Handler {
    Arc::new(|c, _| Reply::Ok(json!({ "echo": c })))
}

#[cfg(unix)]
#[tokio::test]
async fn real_unix_socket() {
    let dir = std::env::temp_dir().join(format!("gpd-ipc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("discord-ipc-0");
    let _ = std::fs::remove_file(&path);
    let listener = tokio::net::UnixListener::bind(&path).unwrap();
    std::env::set_var(PATH_OVERRIDE_ENV, &path);

    tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let _h = serve(sock, echo(), Arc::new(Mutex::new(vec![])), Arc::new(AtomicUsize::new(0)));
        tokio::time::sleep(Duration::from_secs(30)).await;
    });
    talk_over_transport().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[tokio::test]
async fn real_named_pipe() {
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = format!(r"\\.\pipe\gpd-ipc-test-{}", std::process::id());
    let server = ServerOptions::new().first_pipe_instance(true).create(&name).unwrap();
    std::env::set_var(PATH_OVERRIDE_ENV, &name);

    tokio::spawn(async move {
        server.connect().await.unwrap();
        let _h = serve(server, echo(), Arc::new(Mutex::new(vec![])), Arc::new(AtomicUsize::new(0)));
        tokio::time::sleep(Duration::from_secs(30)).await;
    });
    talk_over_transport().await;
}

#[tokio::test]
async fn missing_endpoint_is_a_clean_error_not_a_hang() {
    // Separate process-wide env would race with the tests above; use a unique bogus path instead
    // and call `connect` through the default path logic only when no override is set.
    let res = tokio::time::timeout(Duration::from_secs(2), async {
        std::env::set_var(PATH_OVERRIDE_ENV, if cfg!(windows) { r"\\.\pipe\gpd-definitely-missing" } else { "/nonexistent/discord-ipc-0" });
        transport::connect().await
    })
    .await
    .expect("must fail fast");
    assert!(res.is_err());
}
