//! The state the rest of the app observes. Everything here is `Serialize` so it can go
//! straight to the UI.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Link {
    /// Discord is not running (or its IPC endpoint isn't reachable); we poll quietly.
    WaitingForDiscord,
    Connecting,
    /// Discord is showing its one-time authorization dialog; waiting for the user.
    AwaitingApproval,
    Ready,
    /// The last attempt failed; a retry is scheduled.
    Error { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChannelInfo {
    pub id: String,
    pub guild_id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Participant {
    pub id: String,
    /// Display name: server nickname, else global display name, else username.
    pub name: String,
    pub username: String,
    /// Avatar hash; the CDN URL is `https://cdn.discordapp.com/avatars/{id}/{avatar}.png`.
    pub avatar: Option<String>,
    pub muted: bool,
    pub deafened: bool,
    /// Sharing their screen / Go Live.
    pub streaming: bool,
    pub bot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub link: Link,
    pub user: Option<User>,
    pub channel: Option<ChannelInfo>,
    pub participants: Vec<Participant>,
    /// User ids that are speaking right now.
    pub speaking: Vec<String>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            link: Link::WaitingForDiscord,
            user: None,
            channel: None,
            participants: vec![],
            speaking: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GuildInfo {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VoiceChannelInfo {
    pub id: String,
    pub name: String,
    pub position: i64,
}

// ── Parsing of Discord payloads ──────────────────────────────────────────────

#[derive(Deserialize)]
struct RawUser {
    id: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    global_name: Option<String>,
    #[serde(default)]
    avatar: Option<String>,
    #[serde(default)]
    bot: bool,
}

#[derive(Deserialize, Default)]
struct RawFlags {
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    deaf: bool,
    #[serde(default)]
    self_mute: bool,
    #[serde(default)]
    self_deaf: bool,
    /// Go Live / screen share. Discord's documented RPC voice-state has no such field, so this
    /// relies on the client sending it anyway; absent means `false`.
    #[serde(default)]
    self_stream: bool,
}

#[derive(Deserialize)]
struct RawVoiceState {
    user: RawUser,
    #[serde(default)]
    nick: Option<String>,
    /// Local (this client's) mute of that user.
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    voice_state: RawFlags,
}

/// Parses one entry of `voice_states` / the payload of `VOICE_STATE_*` events.
pub fn parse_participant(v: &Value) -> Option<Participant> {
    let raw: RawVoiceState = serde_json::from_value(v.clone()).ok()?;
    let name = [raw.nick.as_deref(), raw.user.global_name.as_deref(), Some(raw.user.username.as_str())]
        .into_iter()
        .flatten()
        .find(|s| !s.is_empty())
        .unwrap_or("?")
        .to_string();
    Some(Participant {
        id: raw.user.id,
        name,
        username: raw.user.username,
        avatar: raw.user.avatar,
        muted: raw.voice_state.mute || raw.voice_state.self_mute || raw.mute,
        deafened: raw.voice_state.deaf || raw.voice_state.self_deaf,
        streaming: raw.voice_state.self_stream,
        bot: raw.user.bot,
    })
}

/// Parses the answer of `GET_SELECTED_VOICE_CHANNEL`. `Value::Null` means "not in a channel".
pub fn parse_channel(v: &Value) -> Option<(ChannelInfo, Vec<Participant>)> {
    if v.is_null() {
        return None;
    }
    let id = v.get("id")?.as_str()?.to_string();
    let info = ChannelInfo {
        id,
        guild_id: v.get("guild_id").and_then(Value::as_str).map(str::to_string),
        name: v.get("name").and_then(Value::as_str).map(str::to_string),
    };
    let participants = v
        .get("voice_states")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(parse_participant).collect())
        .unwrap_or_default();
    Some((info, participants))
}

pub fn parse_user(v: &Value) -> Option<User> {
    let u = v.get("user")?;
    Some(User {
        id: u.get("id")?.as_str()?.to_string(),
        username: u.get("username").and_then(Value::as_str).unwrap_or("").to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn participant_name_prefers_nick_then_global_then_username() {
        let mk = |nick: Value, global: Value| {
            json!({ "nick": nick, "user": { "id": "1", "username": "u", "global_name": global } })
        };
        assert_eq!(parse_participant(&mk(json!("Nick"), json!("Glob"))).unwrap().name, "Nick");
        assert_eq!(parse_participant(&mk(json!(null), json!("Glob"))).unwrap().name, "Glob");
        assert_eq!(parse_participant(&mk(json!(null), json!(null))).unwrap().name, "u");
    }

    #[test]
    fn participant_mute_flags_are_merged() {
        let v = json!({ "user": { "id": "1", "username": "u" },
                         "voice_state": { "self_mute": true, "deaf": true } });
        let p = parse_participant(&v).unwrap();
        assert!(p.muted && p.deafened);
    }

    #[test]
    fn participant_streaming_flag() {
        let on = json!({ "user": { "id": "1", "username": "u" }, "voice_state": { "self_stream": true } });
        assert!(parse_participant(&on).unwrap().streaming);
        let off = json!({ "user": { "id": "1", "username": "u" }, "voice_state": { "self_mute": true } });
        assert!(!parse_participant(&off).unwrap().streaming, "absent field means not streaming");
    }

    #[test]
    fn channel_null_means_not_in_voice() {
        assert!(parse_channel(&Value::Null).is_none());
    }

    #[test]
    fn channel_with_participants() {
        let v = json!({ "id": "5", "guild_id": "9", "name": "General",
            "voice_states": [ { "user": { "id": "1", "username": "a" } },
                              { "bogus": true } ] });
        let (c, p) = parse_channel(&v).unwrap();
        assert_eq!(c.name.as_deref(), Some("General"));
        assert_eq!(p.len(), 1, "malformed entries are skipped, not fatal");
    }
}
