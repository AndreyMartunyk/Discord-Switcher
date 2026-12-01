mod common;
use common::*;
use discord_ipc::auth::{now_secs, TokenStore};
use discord_ipc::session::{spawn, SessionConfig, SessionHandle};
use discord_ipc::{Link, RpcError, Snapshot};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

fn start(world: &Arc<World>, store: Arc<MemStore>, oauth: Arc<FakeOAuth>) -> SessionHandle {
    let (h, _task) = spawn(SessionConfig::new("client"), world.deps(store, oauth));
    h
}

/// Waits (in virtual time) until the snapshot satisfies `f`.
async fn until(h: &SessionHandle, what: &str, f: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let mut rx = h.subscribe();
    let res = tokio::time::timeout(Duration::from_secs(300), rx.wait_for(|s| f(s))).await;
    let snap = match res {
        Ok(Ok(s)) => Some(s.clone()),
        _ => None,
    };
    snap.unwrap_or_else(|| panic!("timed out waiting for: {what}; last = {:?}", h.snapshot()))
}

fn ready(s: &Snapshot) -> bool {
    s.link == Link::Ready
}

#[tokio::test(start_paused = true)]
async fn stored_token_logs_in_silently_and_reports_channel_with_participants() {
    let world = World::new();
    *world.channel.lock().unwrap() = channel_json("c1", "General", &[("1", "me"), ("2", "bob")]);
    let oauth = FakeOAuth::new();
    let h = start(&world, MemStore::new(Some(tokens("good"))), oauth.clone());

    let s = until(&h, "ready with channel", |s| ready(s) && s.channel.is_some() && s.participants.len() == 2).await;
    assert_eq!(s.channel.unwrap().name.as_deref(), Some("General"));
    assert_eq!(s.user.unwrap().username, "me");
    assert_eq!(world.count("AUTHORIZE"), 0, "no consent dialog when a valid token is stored");
    assert_eq!(oauth.exchanges.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn first_run_authorizes_and_persists_tokens() {
    let world = World::new();
    let store = MemStore::new(None);
    let oauth = FakeOAuth::new();
    let h = start(&world, store.clone(), oauth.clone());

    until(&h, "ready", ready).await;
    assert_eq!(world.count("AUTHORIZE"), 1);
    assert_eq!(oauth.exchanges.load(Ordering::SeqCst), 1);
    assert_eq!(store.load().unwrap().access_token, "good");
}

#[tokio::test(start_paused = true)]
async fn expired_token_is_refreshed_without_a_dialog() {
    let world = World::new();
    let mut stale = tokens("old");
    stale.expires_at = now_secs() - 10;
    let oauth = FakeOAuth::new();
    let h = start(&world, MemStore::new(Some(stale)), oauth.clone());

    until(&h, "ready", ready).await;
    assert_eq!(oauth.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(world.count("AUTHORIZE"), 0);
}

#[tokio::test(start_paused = true)]
async fn rejected_token_falls_back_to_full_authorization() {
    let world = World::new();
    let mut bad = tokens("bad");
    bad.refresh_token = None;
    let store = MemStore::new(Some(bad));
    let h = start(&world, store.clone(), FakeOAuth::new());

    until(&h, "ready", ready).await;
    assert_eq!(world.count("AUTHORIZE"), 1);
    assert_eq!(store.load().unwrap().access_token, "good");
}

#[tokio::test(start_paused = true)]
async fn app_started_before_discord_connects_as_soon_as_discord_appears() {
    // The autostart race: our app launches with Windows, Discord comes up later.
    let world = World::new();
    world.quit_discord();
    let h = start(&world, MemStore::new(Some(tokens("good"))), FakeOAuth::new());

    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(h.snapshot().link, Link::WaitingForDiscord);
    assert_eq!(world.connects.load(Ordering::SeqCst), 0);

    world.start_discord();
    until(&h, "ready after Discord started", ready).await;
}

#[tokio::test(start_paused = true)]
async fn reconnects_by_itself_after_discord_restarts() {
    let world = World::new();
    let h = start(&world, MemStore::new(Some(tokens("good"))), FakeOAuth::new());
    until(&h, "first ready", ready).await;

    world.quit_discord();
    until(&h, "noticed shutdown", |s| s.link == Link::WaitingForDiscord).await;
    assert!(h.snapshot().channel.is_none());

    // Commands fail fast and clearly while it's down.
    assert!(matches!(h.select_voice_channel("x").await, Err(RpcError::NotConnected)));

    tokio::time::sleep(Duration::from_secs(20)).await;
    world.start_discord();
    until(&h, "ready again", ready).await;
    assert_eq!(world.connects.load(Ordering::SeqCst), 2);
    h.select_voice_channel("c2").await.expect("works again after restart");
}

#[tokio::test(start_paused = true)]
async fn hung_discord_is_detected_and_connection_is_recycled() {
    // "Switching just stopped working": Discord keeps the socket open but stops answering.
    let world = World::new();
    let h = start(&world, MemStore::new(Some(tokens("good"))), FakeOAuth::new());
    until(&h, "ready", ready).await;

    world.silent.lock().unwrap().insert("SELECT_VOICE_CHANNEL".into());
    let err = h.select_voice_channel("c2").await.unwrap_err();
    assert!(matches!(err, RpcError::Timeout(_)), "{err:?}");

    // A fresh connection (which answers) is established on its own.
    world.silent.lock().unwrap().clear();
    until(&h, "second connection", |s| ready(s) && s.user.is_some()).await;
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert!(world.connects.load(Ordering::SeqCst) >= 2);
    h.select_voice_channel("c2").await.expect("works on the new connection");
}

#[tokio::test(start_paused = true)]
async fn participants_and_speaking_follow_live_events() {
    let world = World::new();
    *world.channel.lock().unwrap() = channel_json("c1", "General", &[("1", "me")]);
    let h = start(&world, MemStore::new(Some(tokens("good"))), FakeOAuth::new());
    until(&h, "in channel", |s| ready(s) && s.channel.is_some()).await;

    world.push_event("VOICE_STATE_CREATE", json!({ "user": { "id": "2", "username": "bob" }, "nick": "Bobby" }));
    let s = until(&h, "bob joined", |s| s.participants.len() == 2).await;
    assert_eq!(s.participants[1].name, "Bobby");

    world.push_event("SPEAKING_START", json!({ "user_id": "2" }));
    until(&h, "bob speaking", |s| s.speaking == ["2"]).await;
    world.push_event("SPEAKING_STOP", json!({ "user_id": "2" }));
    until(&h, "bob stopped", |s| s.speaking.is_empty()).await;

    world.push_event("VOICE_STATE_UPDATE", json!({ "user": { "id": "2", "username": "bob" },
        "voice_state": { "self_mute": true } }));
    until(&h, "bob muted", |s| s.participants[1].muted).await;

    world.push_event("VOICE_STATE_DELETE", json!({ "user": { "id": "2", "username": "bob" } }));
    until(&h, "bob left", |s| s.participants.len() == 1).await;
}

#[tokio::test(start_paused = true)]
async fn switching_channel_moves_subscriptions_and_refreshes_members() {
    let world = World::new();
    *world.channel.lock().unwrap() = channel_json("c1", "One", &[("1", "me"), ("2", "bob")]);
    let h = start(&world, MemStore::new(Some(tokens("good"))), FakeOAuth::new());
    until(&h, "in c1", |s| ready(s) && s.participants.len() == 2).await;

    *world.channel.lock().unwrap() = channel_json("c2", "Two", &[("1", "me")]);
    world.push_event("VOICE_CHANNEL_SELECT", json!({ "channel_id": "c2", "guild_id": "g1" }));
    let s = until(&h, "moved to c2", |s| s.channel.as_ref().map(|c| c.id.as_str()) == Some("c2")).await;
    assert_eq!(s.participants.len(), 1);

    let seen = world.seen.lock().unwrap().clone();
    let subs_for = |cmd: &str, ch: &str| {
        seen.iter().filter(|(c, a)| c == cmd && a["channel_id"] == ch).count()
    };
    assert_eq!(subs_for("UNSUBSCRIBE", "c1"), 5, "old channel's 5 event streams dropped");
    assert_eq!(subs_for("SUBSCRIBE", "c2"), 5, "new channel's 5 event streams opened");

    *world.channel.lock().unwrap() = serde_json::Value::Null;
    world.push_event("VOICE_CHANNEL_SELECT", json!({ "channel_id": null, "guild_id": null }));
    until(&h, "left voice", |s| s.channel.is_none() && s.participants.is_empty()).await;
}

#[tokio::test(start_paused = true)]
async fn declined_authorization_surfaces_error_and_backs_off() {
    let world = World::new();
    *world.authorize.lock().unwrap() = Reply::Err(5000, "User declined".into());
    let h = start(&world, MemStore::new(None), FakeOAuth::new());

    let s = until(&h, "error state", |s| matches!(s.link, Link::Error { .. })).await;
    match s.link {
        Link::Error { message } => assert!(message.contains("User declined"), "{message}"),
        _ => unreachable!(),
    }

    // Retries are spaced out (2s, 4s, 8s, …) rather than hammering Discord's consent dialog.
    tokio::time::sleep(Duration::from_secs(30)).await;
    let n = world.count("AUTHORIZE");
    assert!((3..=6).contains(&n), "expected a handful of attempts in 30s, got {n}");
}

#[tokio::test(start_paused = true)]
async fn unanswered_authorization_prompt_times_out_instead_of_hanging_forever() {
    let world = World::new();
    *world.authorize.lock().unwrap() = Reply::Silence;
    let h = start(&world, MemStore::new(None), FakeOAuth::new());

    until(&h, "awaiting approval", |s| s.link == Link::AwaitingApproval).await;
    let s = until(&h, "timed out", |s| matches!(s.link, Link::Error { .. })).await;
    match s.link {
        Link::Error { message } => assert!(message.contains("not confirmed"), "{message}"),
        _ => unreachable!(),
    }
}

#[tokio::test(start_paused = true)]
async fn guild_and_channel_listing() {
    let world = World::new();
    let h = start(&world, MemStore::new(Some(tokens("good"))), FakeOAuth::new());
    until(&h, "ready", ready).await;

    assert_eq!(h.get_guilds().await.unwrap()[0].name, "Guild");
    let chans = h.get_voice_channels("g1").await.unwrap();
    let names: Vec<_> = chans.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["First", "Second"], "voice only, ordered by position");
}
