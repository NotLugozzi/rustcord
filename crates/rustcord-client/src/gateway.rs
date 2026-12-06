use crate::error::ClientError;
use crate::identity::{ClientIdentity, GatewayProperties};
use crate::models::{Activity, Channel, Emoji, Guild, GuildSettings, Sticker, GuildMember, MergedPresences, Message, Presence, PresenceStatus, ReactionEmoji, Relationship, Role, User, VoiceState};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;

const GATEWAY_QUERY: &str = "/?v=10&encoding=json&compress=zlib-stream";
const GATEWAY_URL: &str = "wss://gateway.discord.gg/?v=10&encoding=json&compress=zlib-stream";
const MAX_BACKOFF: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub enum GatewayEvent {
    Connecting,
    Connected,
    Resumed,
    Disconnected { reason: String },
    Ready { user: User, guilds: Vec<Guild>, friend_presences: Vec<Presence> },
    Presences(Vec<Presence>),
    MessageCreate(Message),
    TypingStart { channel_id: String, user_id: String },
    PresenceUpdate(Presence),
    MessageUpdate { channel_id: String, id: String, content: Option<String>, edited_timestamp: Option<String>, call: Option<crate::models::CallInfo>, poll: Option<crate::models::Poll> },
    PollVote { channel_id: String, message_id: String, user_id: String, answer_id: u32, added: bool },
    MessageDelete { channel_id: String, id: String },
    ReactionAdd { channel_id: String, message_id: String, user_id: String, emoji: ReactionEmoji },
    ReactionRemove { channel_id: String, message_id: String, user_id: String, emoji: ReactionEmoji },
    ReactionRemoveAll { channel_id: String, message_id: String },
    ReactionRemoveEmoji { channel_id: String, message_id: String, emoji: ReactionEmoji },
    ChannelRecipient { channel_id: String, user: User, added: bool },
    UserUpdate(User),
    SoundboardPlayed { channel_id: String, user_id: String, sound_id: String, volume: f32 },
    PassiveUpdate { guild_id: String, channels: Vec<(String, String)>, voice_states: Vec<VoiceState>, removed_voice_users: Vec<String>, members: Vec<GuildMember>, complete: bool },
    VoiceStateUpdate(VoiceState),
    VoiceServerUpdate { token: String, guild_id: String, endpoint: Option<String> },
    StreamCreate { stream_key: String, rtc_server_id: String, rtc_channel_id: String },
    StreamServerUpdate { stream_key: String, token: String, endpoint: Option<String> },
    StreamDelete { stream_key: String, reason: Option<String> },
    StreamUpdate { stream_key: String, viewer_ids: Vec<String> },
    InitialVoiceStates(Vec<VoiceState>),
    GuildCreate { guild_id: String, roles: Vec<Role>, member_roles: Vec<(String, Vec<String>)> },
    GuildMembersChunk { guild_id: String, members: Vec<GuildMember>, presences: Vec<Presence> },
    ReadState(Vec<ChannelReadState>),
    InitialGuildChannels(Vec<(String, Vec<crate::models::Channel>)>),
    InitialGuildStickers(Vec<(String, Vec<Sticker>)>),
    ChannelUpsert(Channel),
    ChannelDelete { channel_id: String, guild_id: Option<String> },
    GuildUpdate { guild_id: String, name: Option<String>, icon: Option<String> },
    GuildDelete { guild_id: String },
    MessageAck { channel_id: String, message_id: String },
    MessageDeleteBulk { channel_id: String, ids: Vec<String> },
    GuildMemberUpsert { guild_id: String, member: GuildMember },
    GuildMemberRemove { guild_id: String, user_id: String },
    GuildRoleUpsert { guild_id: String, role: Role },
    GuildRoleDelete { guild_id: String, role_id: String },
    GuildEmojisUpdate { guild_id: String, emojis: Vec<Emoji> },
    GuildStickersUpdate { guild_id: String, stickers: Vec<Sticker> },
    GuildSettings(Vec<GuildSettings>),
    ThreadListSync { guild_id: String, channel_ids: Option<Vec<String>>, threads: Vec<Channel> },
    SessionStarted { session_id: String },
    ConnectedAccounts(Vec<crate::spotify::ConnectedAccount>),
    ConnectionsChanged,
    UserSettingsProto(String),
    OwnSessions(SessionPresence),
    MemberListUpdate(crate::member_list::MemberListUpdate),
    CommandIndexStale { guild_id: Option<String> },
    InteractionCreated { id: String, nonce: String },
    InteractionSucceeded { nonce: String },
    InteractionFailed { nonce: String },
    InteractionModal(crate::interactions::Modal),
    ThreadMemberUpdate { thread_id: String, member: crate::models::ThreadMember },
    ThreadMembersUpdate { thread_id: String, guild_id: String, member_count: Option<u32>, added: Vec<String>, removed: Vec<String> },
    RelationshipAdd(Relationship),
    RelationshipRemove { user_id: String },
    RelationshipNickname { user_id: String, nickname: Option<String> },
    VoiceChannelInfo { guild_id: String, channels: Vec<VoiceChannelInfo> },
    VoiceChannelStart { channel_id: String, started: Option<u64> },
    VoiceChannelStatus { channel_id: String, status: Option<String> },
    Unknown { op_name: String, raw: Value },
}

#[derive(Debug, Clone)]
pub struct ChannelReadState {
    pub channel_id: String,
    pub last_message_id: String,
    pub mention_count: u32,
}

#[derive(Deserialize)]
struct Payload {
    op: u8,
    d: Option<Value>,
    s: Option<u64>,
    t: Option<String>,
}

#[derive(Serialize)]
struct Identify<'a> {
    token: &'a str,
    properties: GatewayProperties<'a>,
    capabilities: u64,
}

const CAPABILITIES: u64 = (1 << 12) | (1 << 13) | (1 << 14);


#[derive(Serialize)]
struct Resume<'a> {
    token: &'a str,
    session_id: &'a str,
    seq: u64,
}

pub fn presence_frame(status: &str, activities: &[Value]) -> String {
    json!({ "op": 3, "d": { "since": 0, "activities": activities, "status": status, "afk": false } }).to_string()
}

pub fn voice_state_update_frame(guild_id: Option<&str>, channel_id: Option<&str>, self_mute: bool, self_deaf: bool, self_video: bool) -> String {
    json!({
        "op": 4,
        "d": {
            "guild_id": guild_id,
            "channel_id": channel_id,
            "self_mute": self_mute,
            "self_deaf": self_deaf,
            "self_video": self_video,
        }
    })
    .to_string()
}

pub fn request_guild_members_frame(guild_id: &str) -> String {
    json!({
        "op": 8,
        "d": {
            "guild_id": guild_id,
            "query": "",
            "limit": 0,
            "presences": true,
        }
    })
    .to_string()
}

#[derive(Default)]
struct Session {
    session_id: Option<String>,
    seq: Option<u64>,
    resume_gateway_url: Option<String>,
}

pub struct Gateway {
    token: String,
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    #[tokio::test]
    async fn cancelled_gateway_stops_before_connecting_or_reconnecting() {
        let gateway = Gateway::new("synthetic-token");
        let (events, _event_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = mpsc::unbounded_channel();
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(true);
        let task = tokio::spawn(async move { gateway.run_with_cancel(events, out_rx, cancel_rx).await });
        tokio::time::timeout(Duration::from_secs(1), task).await.expect("cancel must stop task").unwrap().unwrap();
        assert!(out_tx.send("obsolete command".into()).is_err());
        drop(cancel_tx);
    }

    #[tokio::test]
    async fn cancellation_interrupts_reconnect_backoff() {
        let gateway = Gateway::new("synthetic-token");
        let (events, mut event_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = mpsc::unbounded_channel();
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        let task = tokio::spawn(async move { gateway.run_with_url(events, out_rx, cancel_rx, "not a websocket URL").await });
        assert!(matches!(tokio::time::timeout(Duration::from_secs(2), event_rx.recv()).await.unwrap(), Some(GatewayEvent::Connecting)));
        assert!(matches!(tokio::time::timeout(Duration::from_secs(2), event_rx.recv()).await.unwrap(), Some(GatewayEvent::Disconnected { .. })));
        cancel_tx.send(true).unwrap();
        tokio::time::timeout(Duration::from_millis(500), task).await.expect("backoff must be cancellable").unwrap().unwrap();
        assert!(out_tx.send("obsolete command".into()).is_err());
    }
}

impl Gateway {
    pub fn new(token: impl Into<String>) -> Self {
        Self { token: token.into() }
    }

    pub async fn run(
        &self,
        tx: mpsc::UnboundedSender<GatewayEvent>,
        outgoing: mpsc::UnboundedReceiver<String>,
    ) -> Result<(), ClientError> {
        let (_cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        self.run_with_cancel(tx, outgoing, cancel_rx).await
    }

    pub async fn run_with_cancel(
        &self,
        tx: mpsc::UnboundedSender<GatewayEvent>,
        outgoing: mpsc::UnboundedReceiver<String>,
        cancel: tokio::sync::watch::Receiver<bool>,
    ) -> Result<(), ClientError> {
        self.run_with_url(tx, outgoing, cancel, GATEWAY_URL).await
    }

    async fn run_with_url(
        &self,
        tx: mpsc::UnboundedSender<GatewayEvent>,
        mut outgoing: mpsc::UnboundedReceiver<String>,
        mut cancel: tokio::sync::watch::Receiver<bool>,
        fallback_url: &str,
    ) -> Result<(), ClientError> {
        let mut session = Session::default();
        let mut backoff = Duration::from_secs(1);

        loop {
            let _ = tx.send(GatewayEvent::Connecting);
            if *cancel.borrow() { return Ok(()); }
            let result = tokio::select! {
                _ = cancel.changed() => return Ok(()),
                result = self.connect_and_run(&tx, &mut outgoing, &mut session, fallback_url) => result,
            };
            match result {
                Ok(()) => {
                    backoff = Duration::from_secs(1);
                }
                Err(e) => {
                    tracing::warn!("gateway connection ended: {e}");
                    let _ = tx.send(GatewayEvent::Disconnected { reason: e.to_string() });
                    tokio::select! {
                        _ = cancel.changed() => return Ok(()),
                        _ = tokio::time::sleep(backoff) => {}
                    }
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                }
            }
        }
    }

    async fn connect_and_run(
        &self,
        tx: &mpsc::UnboundedSender<GatewayEvent>,
        outgoing: &mut mpsc::UnboundedReceiver<String>,
        session: &mut Session,
        fallback_url: &str,
    ) -> Result<(), ClientError> {
        let url = session.resume_gateway_url.as_deref().unwrap_or(fallback_url);
        let (ws_stream, _) = tokio_tungstenite::connect_async(url).await?;
        let (write, read) = ws_stream.split();
        let mut write = write.with(|message: WsMessage| {
            crate::devtools::record_ws_message(crate::devtools::SocketKind::Gateway, crate::devtools::Direction::Outgoing, &message);
            futures_util::future::ready(Ok::<_, tokio_tungstenite::tungstenite::Error>(message))
        });
        let mut zlib = ZlibStream::default();
        let mut read = read
            .filter_map(move |frame| {
                futures_util::future::ready(match frame {
                    Ok(WsMessage::Binary(chunk)) => match zlib.push(&chunk) {
                        Ok(text) => text.map(|t| Ok(WsMessage::Text(t))),
                        Err(e) => Some(Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e).into())),
                    },
                    other => Some(other),
                })
            })
            .inspect(|frame| {
            if let Ok(message) = frame {
                crate::devtools::record_ws_message(crate::devtools::SocketKind::Gateway, crate::devtools::Direction::Incoming, message);
            }
        });

        let hello = read
            .next()
            .await
            .ok_or_else(|| ClientError::GatewayClosed("no hello frame".into()))??;
        let hello_payload: Payload = serde_json::from_str(&hello.into_text()?)?;
        let heartbeat_interval = hello_payload
            .d
            .and_then(|d| d.get("heartbeat_interval").and_then(Value::as_u64))
            .unwrap_or(41250);

        match (&session.session_id, session.seq) {
            (Some(session_id), Some(seq)) => {
                let resume = Resume { token: &self.token, session_id, seq };
                let resume_payload = json!({ "op": 6, "d": resume });
                write.send(WsMessage::Text(resume_payload.to_string())).await?;
            }
            _ => {
                let identify = Identify {
                    token: &self.token,
                    properties: ClientIdentity::current().gateway_properties(),
                    capabilities: CAPABILITIES,
                };
                let identify_payload = json!({ "op": 2, "d": identify });
                write.send(WsMessage::Text(identify_payload.to_string())).await?;
            }
        }

        let _ = tx.send(GatewayEvent::Connected);

        let (heartbeat_tx, mut heartbeat_rx) = mpsc::unbounded_channel::<()>();
        let heartbeat_task = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(heartbeat_interval));
            loop {
                interval.tick().await;
                if heartbeat_tx.send(()).is_err() {
                    break;
                }
            }
        });

        let result = loop {
            tokio::select! {
                frame = read.next() => {
                    let Some(frame) = frame else {
                        break Err(ClientError::GatewayClosed("stream ended".into()));
                    };
                    let frame = match frame {
                        Ok(f) => f,
                        Err(e) => break Err(e.into()),
                    };
                    match frame {
                        WsMessage::Ping(payload) => {
                            if let Err(e) = write.send(WsMessage::Pong(payload)).await {
                                break Err(e.into());
                            }
                        }
                        WsMessage::Close(frame) => {
                            let reason = frame.map(|f| format!("{}: {}", f.code, f.reason)).unwrap_or_else(|| "closed".into());
                            let resumable = frame_is_resumable(&reason);
                            if !resumable {
                                session.session_id = None;
                                session.seq = None;
                                session.resume_gateway_url = None;
                            }
                            break Err(ClientError::GatewayClosed(reason));
                        }
                        WsMessage::Text(text) => {
                            let payload: Payload = match serde_json::from_str(&text) {
                                Ok(p) => p,
                                Err(e) => break Err(e.into()),
                            };
                            if let Some(seq) = payload.s {
                                session.seq = Some(seq);
                            }
                            match payload.op {
                                1 => {
                                    if let Err(e) = write.send(WsMessage::Text(json!({ "op": 1, "d": null }).to_string())).await {
                                        break Err(e.into());
                                    }
                                }
                                7 => {
                                    break Err(ClientError::GatewayClosed("reconnect requested".into()));
                                }
                                9 => {
                                    let resumable = payload.d.and_then(|d| d.as_bool()).unwrap_or(false);
                                    if !resumable {
                                        session.session_id = None;
                                        session.seq = None;
                                        session.resume_gateway_url = None;
                                    }
                                    break Err(ClientError::GatewayClosed("invalid session".into()));
                                }
                                0 => {
                                    if payload.t.as_deref() == Some("READY") {
                                        if let Some(data) = &payload.d {
                                            session.session_id = data.get("session_id").and_then(Value::as_str).map(str::to_string);
                                            session.resume_gateway_url = data
                                                .get("resume_gateway_url")
                                                .and_then(Value::as_str)
                                                .map(|u| format!("{u}{GATEWAY_QUERY}"));
                                        }
                                    }
                                    if let Err(e) = self.handle_frame(payload, tx) {
                                        break Err(e);
                                    }
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
                Some(frame) = outgoing.recv() => {
                    if let Err(e) = write.send(WsMessage::Text(frame)).await {
                        break Err(e.into());
                    }
                }
                _ = heartbeat_rx.recv() => {
                    if let Err(e) = write.send(WsMessage::Text(json!({ "op": 1, "d": null }).to_string())).await {
                        break Err(e.into());
                    }
                }
            }
        };

        heartbeat_task.abort();
        result
    }

    fn handle_frame(&self, payload: Payload, tx: &mpsc::UnboundedSender<GatewayEvent>) -> Result<(), ClientError> {
        let Some(data) = payload.d else { return Ok(()) };
        let event = match payload.t.as_deref() {
            Some("READY") => {
                if let Some(session_id) = data["session_id"].as_str() {
                    let _ = tx.send(GatewayEvent::SessionStarted { session_id: session_id.to_string() });
                }
                let accounts: Vec<crate::spotify::ConnectedAccount> = data["connected_accounts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|account| serde_json::from_value(account.clone()).ok())
                    .collect();
                let _ = tx.send(GatewayEvent::ConnectedAccounts(accounts));
                if let Some(proto) = data["user_settings_proto"].as_str() {
                    let _ = tx.send(GatewayEvent::UserSettingsProto(proto.to_string()));
                }
                let user: User = serde_json::from_value(data["user"].clone())?;
                let guilds: Vec<Guild> = serde_json::from_value(data["guilds"].clone())?;
                let voice_states = parse_initial_voice_states(data.get("guilds"));
                tracing::info!("READY supplied {} initial voice states", voice_states.len());
                if !voice_states.is_empty() {
                    let _ = tx.send(GatewayEvent::InitialVoiceStates(voice_states));
                }
                let mut friend_presences = parse_presence_list(data.get("presences"));
                match data.get("merged_presences") {
                    Some(v) => {
                        friend_presences.extend(parse_merged_presences(v));
                    }
                    None => {
                        tracing::debug!("READY has no merged_presences field");
                    }
                }
                deduplicate_presences(&mut friend_presences);
                tracing::info!("READY supplied {} friend presences", friend_presences.len());
                let guild_channels = parse_initial_guild_channels(data.get("guilds"));
                tracing::info!("READY supplied channels for {} guilds", guild_channels.len());
                if !guild_channels.is_empty() {
                    let _ = tx.send(GatewayEvent::InitialGuildChannels(guild_channels));
                }
                let guild_stickers = parse_initial_guild_stickers(data.get("guilds"));
                tracing::info!("READY supplied stickers for {} guilds", guild_stickers.len());
                if !guild_stickers.is_empty() {
                    let _ = tx.send(GatewayEvent::InitialGuildStickers(guild_stickers));
                }
                let guild_settings = parse_versioned_entries::<GuildSettings>(data.get("user_guild_settings"));
                tracing::info!("READY supplied {} notification settings", guild_settings.len());
                if !guild_settings.is_empty() {
                    let _ = tx.send(GatewayEvent::GuildSettings(guild_settings));
                }
                let read_state = parse_read_state(data.get("read_state"));
                tracing::info!("READY supplied {} channel read states", read_state.len());
                if !read_state.is_empty() {
                    let _ = tx.send(GatewayEvent::ReadState(read_state));
                }
                let ready = GatewayEvent::Ready { user, guilds, friend_presences };
                match own_sessions(data.get("sessions")) {
                    Some(sessions) => {
                        let _ = tx.send(ready);
                        GatewayEvent::OwnSessions(sessions)
                    }
                    None => ready,
                }
            }
            Some("SESSIONS_REPLACE") => match own_sessions(Some(&data)) {
                Some(sessions) => GatewayEvent::OwnSessions(sessions),
                None => return Ok(()),
            },
            Some("RESUMED") => GatewayEvent::Resumed,
            Some("READY_SUPPLEMENTAL") => {
                let mut presences = parse_presence_list(data.get("presences"));
                if let Some(merged) = data.get("merged_presences") {
                    presences.extend(parse_merged_presences(merged));
                }
                deduplicate_presences(&mut presences);

                let voice_states = parse_initial_voice_states(data.get("guilds"));
                tracing::info!("READY_SUPPLEMENTAL supplied {} initial voice states", voice_states.len());
                if !voice_states.is_empty() {
                    let _ = tx.send(GatewayEvent::InitialVoiceStates(voice_states));
                }

                GatewayEvent::Presences(presences)
            }
            Some("MESSAGE_ACK") => {
                let channel_id = data["channel_id"].as_str().unwrap_or_default().to_string();
                let message_id = data["message_id"].as_str().unwrap_or_default().to_string();
                GatewayEvent::MessageAck { channel_id, message_id }
            }
            Some("MESSAGE_CREATE") => {
                let message: Message = serde_json::from_value(data)?;
                GatewayEvent::MessageCreate(message)
            }
            Some("TYPING_START") => {
                let channel_id = data["channel_id"].as_str().unwrap_or_default().to_string();
                let user_id = data["user_id"].as_str().unwrap_or_default().to_string();
                GatewayEvent::TypingStart { channel_id, user_id }
            }
            Some("MESSAGE_UPDATE") => {
                let text = |k: &str| data[k].as_str().map(str::to_string);
                GatewayEvent::MessageUpdate {
                    channel_id: text("channel_id").unwrap_or_default(),
                    id: text("id").unwrap_or_default(),
                    content: text("content"),
                    edited_timestamp: text("edited_timestamp"),
                    call: serde_json::from_value(data["call"].clone()).ok(),
                    poll: serde_json::from_value(data["poll"].clone()).ok(),
                }
            }
            Some(
                name @ ("MESSAGE_DELETE_BULK"
                | "MESSAGE_POLL_VOTE_ADD"
                | "MESSAGE_POLL_VOTE_REMOVE"
                | "GUILD_MEMBER_ADD"
                | "GUILD_MEMBER_UPDATE"
                | "GUILD_MEMBER_REMOVE"
                | "GUILD_ROLE_CREATE"
                | "GUILD_ROLE_UPDATE"
                | "GUILD_ROLE_DELETE"
                | "GUILD_EMOJIS_UPDATE"
                | "GUILD_STICKERS_UPDATE"
                | "USER_GUILD_SETTINGS_UPDATE"
                | "RELATIONSHIP_ADD"
                | "RELATIONSHIP_UPDATE"
                | "CHANNEL_INFO"
                | "VOICE_CHANNEL_START_TIME_UPDATE"
                | "VOICE_CHANNEL_STATUS_UPDATE"
                | "RELATIONSHIP_REMOVE"
                | "MESSAGE_REACTION_REMOVE_EMOJI"
                | "CHANNEL_RECIPIENT_ADD"
                | "CHANNEL_RECIPIENT_REMOVE"
                | "USER_UPDATE"
                | "PASSIVE_UPDATE_V1"
                | "PASSIVE_UPDATE_V2"
                | "VOICE_CHANNEL_EFFECT_SEND"),
            ) => match parse_entity_dispatch(name, &data) {
                Some(event) => event,
                None => {
                    tracing::debug!(event = name, "could not parse gateway dispatch");
                    return Ok(());
                }
            },
            Some("MESSAGE_DELETE") => GatewayEvent::MessageDelete {
                channel_id: data["channel_id"].as_str().unwrap_or_default().to_string(),
                id: data["id"].as_str().unwrap_or_default().to_string(),
            },
            Some("MESSAGE_REACTION_ADD_MANY") => {
                let channel_id = data["channel_id"].as_str().unwrap_or_default();
                let message_id = data["message_id"].as_str().unwrap_or_default();
                for reaction in data["reactions"].as_array().into_iter().flatten() {
                    let Ok(emoji) = serde_json::from_value::<ReactionEmoji>(reaction["emoji"].clone()) else { continue };
                    for user_id in reaction["users"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                        let _ = tx.send(GatewayEvent::ReactionAdd {
                            channel_id: channel_id.to_string(),
                            message_id: message_id.to_string(),
                            user_id: user_id.to_string(),
                            emoji: emoji.clone(),
                        });
                    }
                }
                return Ok(());
            }
            Some("MESSAGE_REACTION_ADD") | Some("MESSAGE_REACTION_REMOVE") => {
                let text = |k: &str| data[k].as_str().unwrap_or_default().to_string();
                let emoji: ReactionEmoji = serde_json::from_value(data["emoji"].clone())?;
                let channel_id = text("channel_id");
                let message_id = text("message_id");
                let user_id = text("user_id");
                if payload.t.as_deref() == Some("MESSAGE_REACTION_ADD") {
                    GatewayEvent::ReactionAdd { channel_id, message_id, user_id, emoji }
                } else {
                    GatewayEvent::ReactionRemove { channel_id, message_id, user_id, emoji }
                }
            }
            Some("MESSAGE_REACTION_REMOVE_ALL") => GatewayEvent::ReactionRemoveAll {
                channel_id: data["channel_id"].as_str().unwrap_or_default().to_string(),
                message_id: data["message_id"].as_str().unwrap_or_default().to_string(),
            },
            Some("PRESENCE_UPDATE") => {
                let presence: Presence = serde_json::from_value(data)?;
                GatewayEvent::PresenceUpdate(presence)
            }
            Some("VOICE_STATE_UPDATE") => {
                let voice_state: VoiceState = serde_json::from_value(data)?;
                GatewayEvent::VoiceStateUpdate(voice_state)
            }
            Some("GUILD_CREATE") => {
                let guild_id = data["id"].as_str().unwrap_or_default().to_string();
                let roles: Vec<Role> = serde_json::from_value(data["roles"].clone()).unwrap_or_default();
                let member_roles: Vec<(String, Vec<String>)> = data["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|member| {
                        let user_id = member["user"]["id"].as_str()?.to_string();
                        let roles: Vec<String> = serde_json::from_value(member["roles"].clone()).unwrap_or_default();
                        Some((user_id, roles))
                    })
                    .collect();
                let threads = parse_guild_threads(&data, &guild_id, None);
                let _ = tx.send(GatewayEvent::ThreadListSync { guild_id: guild_id.clone(), channel_ids: None, threads });
                GatewayEvent::GuildCreate { guild_id, roles, member_roles }
            }
            Some("USER_CONNECTIONS_UPDATE") => GatewayEvent::ConnectionsChanged,
            Some("USER_SETTINGS_PROTO_UPDATE") => match (data["settings"]["type"].as_u64(), data["settings"]["proto"].as_str()) {
                (Some(1), Some(proto)) => GatewayEvent::UserSettingsProto(proto.to_string()),
                _ => return Ok(()),
            },
            Some("GUILD_MEMBER_LIST_UPDATE") => match crate::member_list::MemberListUpdate::parse(&data) {
                Some(update) => GatewayEvent::MemberListUpdate(update),
                None => return Ok(()),
            },
            Some("GUILD_APPLICATION_COMMAND_INDEX_UPDATE") => GatewayEvent::CommandIndexStale { guild_id: data["guild_id"].as_str().map(str::to_string) },
            Some("USER_APPLICATION_UPDATE") | Some("USER_APPLICATION_REMOVE") => GatewayEvent::CommandIndexStale { guild_id: None },
            Some("INTERACTION_CREATE") => {
                let id = data["id"].as_str().unwrap_or_default().to_string();
                let nonce = data["nonce"].as_str().unwrap_or_default().to_string();
                GatewayEvent::InteractionCreated { id, nonce }
            }
            Some("INTERACTION_SUCCESS") => GatewayEvent::InteractionSucceeded { nonce: data["nonce"].as_str().unwrap_or_default().to_string() },
            Some("INTERACTION_FAILURE") => GatewayEvent::InteractionFailed { nonce: data["nonce"].as_str().unwrap_or_default().to_string() },
            Some("INTERACTION_MODAL_CREATE") => match crate::interactions::Modal::parse(&data) {
                Some(modal) => GatewayEvent::InteractionModal(modal),
                None => {
                    tracing::warn!("couldn't read a bot's form");
                    return Ok(());
                }
            },
            Some("THREAD_CREATE") | Some("THREAD_UPDATE") => {
                let channel: Channel = serde_json::from_value(data)?;
                GatewayEvent::ChannelUpsert(channel)
            }
            Some("THREAD_DELETE") => {
                let channel_id = data["id"].as_str().unwrap_or_default().to_string();
                let guild_id = data["guild_id"].as_str().map(str::to_string);
                GatewayEvent::ChannelDelete { channel_id, guild_id }
            }
            Some("THREAD_LIST_SYNC") => {
                let guild_id = data["guild_id"].as_str().unwrap_or_default().to_string();
                let channel_ids = data.get("channel_ids").and_then(|ids| serde_json::from_value(ids.clone()).ok());
                let threads = parse_guild_threads(&data, &guild_id, data.get("members"));
                GatewayEvent::ThreadListSync { guild_id, channel_ids, threads }
            }
            Some("THREAD_MEMBER_UPDATE") => {
                let thread_id = data["id"].as_str().unwrap_or_default().to_string();
                let member: crate::models::ThreadMember = serde_json::from_value(data)?;
                GatewayEvent::ThreadMemberUpdate { thread_id, member }
            }
            Some("THREAD_MEMBERS_UPDATE") => {
                let thread_id = data["id"].as_str().unwrap_or_default().to_string();
                let guild_id = data["guild_id"].as_str().unwrap_or_default().to_string();
                let member_count = data["member_count"].as_u64().map(|count| count as u32);
                let added = data["added_members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|member| member["user_id"].as_str().map(str::to_string))
                    .collect();
                let removed = serde_json::from_value(data["removed_member_ids"].clone()).unwrap_or_default();
                GatewayEvent::ThreadMembersUpdate { thread_id, guild_id, member_count, added, removed }
            }
            Some("CHANNEL_CREATE") | Some("CHANNEL_UPDATE") => {
                let channel: Channel = serde_json::from_value(data)?;
                GatewayEvent::ChannelUpsert(channel)
            }
            Some("CHANNEL_DELETE") => {
                let channel_id = data["id"].as_str().unwrap_or_default().to_string();
                let guild_id = data["guild_id"].as_str().map(str::to_string);
                GatewayEvent::ChannelDelete { channel_id, guild_id }
            }
            Some("GUILD_UPDATE") => {
                let guild_id = data["id"].as_str().unwrap_or_default().to_string();
                let name = data["name"].as_str().map(str::to_string);
                let icon = data["icon"].as_str().map(str::to_string);
                GatewayEvent::GuildUpdate { guild_id, name, icon }
            }
            Some("GUILD_DELETE") => {
                let guild_id = data["id"].as_str().unwrap_or_default().to_string();
                if data["unavailable"].as_bool().unwrap_or(false) {
                    tracing::debug!("guild {guild_id} is temporarily unavailable, not removing");
                    return Ok(());
                }
                GatewayEvent::GuildDelete { guild_id }
            }
            Some("GUILD_MEMBERS_CHUNK") => {
                let guild_id = data["guild_id"].as_str().unwrap_or_default().to_string();
                let members: Vec<GuildMember> = serde_json::from_value(data["members"].clone()).unwrap_or_default();
                let presences: Vec<Presence> = serde_json::from_value(data["presences"].clone()).unwrap_or_default();
                GatewayEvent::GuildMembersChunk { guild_id, members, presences }
            }
            Some("VOICE_SERVER_UPDATE") => GatewayEvent::VoiceServerUpdate {
                token: data["token"].as_str().unwrap_or_default().to_string(),
                guild_id: data["guild_id"].as_str().or(data["channel_id"].as_str()).unwrap_or_default().to_string(),
                endpoint: data["endpoint"].as_str().map(str::to_string),
            },
            Some("STREAM_CREATE") => {
                let id = |key: &str| data[key].as_str().map(str::to_string)
                    .or_else(|| data[key].as_u64().map(|value| value.to_string()))
                    .unwrap_or_default();
                let stream_key = id("stream_key");
                let rtc_server_id = id("rtc_server_id");
                let rtc_channel_id = id("rtc_channel_id");
                tracing::info!(
                    has_stream_key = !stream_key.is_empty(),
                    has_rtc_server_id = !rtc_server_id.is_empty(),
                    has_rtc_channel_id = !rtc_channel_id.is_empty(),
                    "received STREAM_CREATE"
                );
                GatewayEvent::StreamCreate {
                    stream_key,
                    rtc_server_id,
                    rtc_channel_id,
                }
            }
            Some("STREAM_SERVER_UPDATE") => GatewayEvent::StreamServerUpdate {
                stream_key: data["stream_key"].as_str().unwrap_or_default().to_string(),
                token: data["token"].as_str().unwrap_or_default().to_string(),
                endpoint: data["endpoint"].as_str().map(str::to_string),
            },
            Some("STREAM_DELETE") => GatewayEvent::StreamDelete {
                stream_key: data["stream_key"].as_str().unwrap_or_default().to_string(),
                reason: data["reason"].as_str().map(str::to_string),
            },
            Some("STREAM_UPDATE") => GatewayEvent::StreamUpdate {
                stream_key: data["stream_key"].as_str().unwrap_or_default().to_string(),
                viewer_ids: data["viewer_ids"].as_array().map(|ids| ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            },
            Some(other) => {
                if other.starts_with("STREAM_") {
                    tracing::warn!(event = other, "unhandled stream gateway dispatch");
                }
                GatewayEvent::Unknown { op_name: other.to_string(), raw: data }
            }
            None => return Ok(()),
        };
        let _ = tx.send(event);
        Ok(())
    }
}

fn parse_versioned_entries<T: serde::de::DeserializeOwned>(value: Option<&Value>) -> Vec<T> {
    let entries = match value {
        Some(Value::Array(items)) => items.as_slice(),
        Some(other) => other.get("entries").and_then(Value::as_array).map_or(&[][..], Vec::as_slice),
        None => &[],
    };
    entries.iter().filter_map(|entry| serde_json::from_value(entry.clone()).ok()).collect()
}

fn parse_entity_dispatch(name: &str, data: &Value) -> Option<GatewayEvent> {
    let text = |key: &str| data[key].as_str().map(str::to_string);
    let guild_id = || text("guild_id");
    match name {
        "MESSAGE_POLL_VOTE_ADD" | "MESSAGE_POLL_VOTE_REMOVE" => Some(GatewayEvent::PollVote {
            channel_id: text("channel_id")?,
            message_id: text("message_id")?,
            user_id: text("user_id")?,
            answer_id: u32::try_from(data["answer_id"].as_u64()?).ok()?,
            added: name == "MESSAGE_POLL_VOTE_ADD",
        }),
        "MESSAGE_DELETE_BULK" => {
            let ids = data["ids"].as_array()?.iter().filter_map(Value::as_str).map(str::to_string).collect();
            Some(GatewayEvent::MessageDeleteBulk { channel_id: text("channel_id")?, ids })
        }
        "GUILD_MEMBER_ADD" | "GUILD_MEMBER_UPDATE" => {
            let mut member = data.clone();
            if member["joined_at"].is_null() {
                member["joined_at"] = Value::String(String::new());
            }
            let member: GuildMember = serde_json::from_value(member).ok()?;
            Some(GatewayEvent::GuildMemberUpsert { guild_id: guild_id()?, member })
        }
        "GUILD_MEMBER_REMOVE" => Some(GatewayEvent::GuildMemberRemove {
            guild_id: guild_id()?,
            user_id: data["user"]["id"].as_str()?.to_string(),
        }),
        "GUILD_ROLE_CREATE" | "GUILD_ROLE_UPDATE" => Some(GatewayEvent::GuildRoleUpsert {
            guild_id: guild_id()?,
            role: serde_json::from_value(data["role"].clone()).ok()?,
        }),
        "GUILD_ROLE_DELETE" => Some(GatewayEvent::GuildRoleDelete { guild_id: guild_id()?, role_id: text("role_id")? }),
        "GUILD_EMOJIS_UPDATE" => Some(GatewayEvent::GuildEmojisUpdate {
            guild_id: guild_id()?,
            emojis: serde_json::from_value(data["emojis"].clone()).ok()?,
        }),
        "GUILD_STICKERS_UPDATE" => Some(GatewayEvent::GuildStickersUpdate {
            guild_id: guild_id()?,
            stickers: serde_json::from_value(data["stickers"].clone()).ok()?,
        }),
        "USER_GUILD_SETTINGS_UPDATE" => serde_json::from_value(data.clone()).ok().map(|s| GatewayEvent::GuildSettings(vec![s])),
        "RELATIONSHIP_ADD" => serde_json::from_value(data.clone()).ok().map(GatewayEvent::RelationshipAdd),
        "RELATIONSHIP_REMOVE" => Some(GatewayEvent::RelationshipRemove { user_id: text("id")? }),
        "MESSAGE_REACTION_REMOVE_EMOJI" => Some(GatewayEvent::ReactionRemoveEmoji {
            channel_id: text("channel_id")?,
            message_id: text("message_id")?,
            emoji: serde_json::from_value(data["emoji"].clone()).ok()?,
        }),
        "CHANNEL_RECIPIENT_ADD" | "CHANNEL_RECIPIENT_REMOVE" => Some(GatewayEvent::ChannelRecipient {
            channel_id: text("channel_id")?,
            user: serde_json::from_value(data["user"].clone()).ok()?,
            added: name == "CHANNEL_RECIPIENT_ADD",
        }),
        "USER_UPDATE" => serde_json::from_value(data.clone()).ok().map(GatewayEvent::UserUpdate),
        "VOICE_CHANNEL_EFFECT_SEND" => Some(GatewayEvent::SoundboardPlayed {
            channel_id: text("channel_id")?,
            user_id: text("user_id")?,
            sound_id: text("sound_id").or_else(|| data["sound_id"].as_u64().map(|id| id.to_string()))?,
            volume: data["sound_volume"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32,
        }),
        "PASSIVE_UPDATE_V1" | "PASSIVE_UPDATE_V2" => {
            let guild_id = guild_id()?;
            let list = |a: &str, b: &str| data[a].as_array().or_else(|| data[b].as_array()).cloned().unwrap_or_default();
            let channels = list("updated_channels", "channels")
                .iter()
                .filter_map(|c| Some((c["id"].as_str()?.to_string(), c["last_message_id"].as_str()?.to_string())))
                .collect();
            let voice_states = list("updated_voice_states", "voice_states")
                .into_iter()
                .filter_map(|mut vs| {
                    vs["guild_id"] = Value::String(guild_id.clone());
                    serde_json::from_value(vs).ok()
                })
                .collect();
            let removed_voice_users = list("removed_voice_states", "removed_voice_states").iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
            let members = list("updated_members", "members")
                .into_iter()
                .filter_map(|mut m| {
                    if m["joined_at"].is_null() {
                        m["joined_at"] = Value::String(String::new());
                    }
                    serde_json::from_value(m).ok()
                })
                .collect();
            Some(GatewayEvent::PassiveUpdate { guild_id, channels, voice_states, removed_voice_users, members, complete: name == "PASSIVE_UPDATE_V1" })
        }
        "CHANNEL_INFO" => Some(GatewayEvent::VoiceChannelInfo {
            guild_id: guild_id()?,
            channels: data["channels"].as_array().into_iter().flatten().filter_map(|channel| {
                Some(VoiceChannelInfo {
                    channel_id: channel["id"].as_str()?.to_string(),
                    started: voice_start_time(&channel["voice_start_time"]),
                    status: channel["status"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string),
                })
            }).collect(),
        }),
        "VOICE_CHANNEL_START_TIME_UPDATE" => Some(GatewayEvent::VoiceChannelStart { channel_id: text("id")?, started: voice_start_time(&data["voice_start_time"]) }),
        "VOICE_CHANNEL_STATUS_UPDATE" => Some(GatewayEvent::VoiceChannelStatus { channel_id: text("id")?, status: text("status").filter(|s| !s.trim().is_empty()) }),
        "RELATIONSHIP_UPDATE" => Some(GatewayEvent::RelationshipNickname { user_id: text("id")?, nickname: text("nickname").filter(|n| !n.is_empty()) }),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceChannelInfo {
    pub channel_id: String,
    pub started: Option<u64>,
    pub status: Option<String>,
}

fn voice_start_time(value: &Value) -> Option<u64> {
    match value {
        Value::Number(seconds) => seconds.as_u64(),
        Value::String(text) => text.parse().ok().or_else(|| chrono::DateTime::parse_from_rfc3339(text).ok().and_then(|t| u64::try_from(t.timestamp()).ok())),
        _ => None,
    }
    .filter(|seconds| *seconds > 0)
}

pub fn channel_info_request_frame(guild_id: &str) -> String {
    json!({ "op": 43, "d": { "guild_id": guild_id, "fields": ["status", "voice_start_time"] } }).to_string()
}

fn parse_initial_voice_states(guilds: Option<&Value>) -> Vec<VoiceState> {
    let mut voice_states = Vec::new();
    let Some(guilds) = guilds.and_then(Value::as_array) else { return voice_states };
    for guild in guilds {
        let guild_id = guild.get("id").and_then(Value::as_str);
        let Some(states) = guild.get("voice_states").and_then(Value::as_array) else { continue };
        for state in states {
            let mut state = state.clone();
            if state.get("guild_id").and_then(Value::as_str).is_none() {
                if let (Some(guild_id), Some(object)) = (guild_id, state.as_object_mut()) {
                    object.insert("guild_id".to_string(), Value::String(guild_id.to_string()));
                }
            }
            match serde_json::from_value::<VoiceState>(state) {
                Ok(state) => voice_states.push(state),
                Err(error) => tracing::debug!("skipping malformed initial voice state: {error}"),
            }
        }
    }
    voice_states
}

fn frame_is_resumable(reason: &str) -> bool {
    !reason.starts_with("1000") && !reason.starts_with("1001") && !reason.starts_with("4004")
}

pub(crate) fn parse_guild_threads(container: &Value, guild_id: &str, members: Option<&Value>) -> Vec<Channel> {
    let memberships: std::collections::HashMap<&str, &Value> = members
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|member| Some((member.get("id")?.as_str()?, member)))
        .collect();
    container
        .get("threads")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|raw| {
            let mut raw = raw.clone();
            let obj = raw.as_object_mut()?;
            obj.entry("guild_id").or_insert_with(|| Value::String(guild_id.to_string()));
            let thread_id = obj.get("id")?.as_str()?.to_string();
            if let Some(member) = memberships.get(thread_id.as_str()) {
                obj.entry("member").or_insert_with(|| (*member).clone());
            }
            serde_json::from_value(raw).ok()
        })
        .collect()
}

fn parse_initial_guild_channels(guilds: Option<&Value>) -> Vec<(String, Vec<crate::models::Channel>)> {
    let Some(guilds) = guilds.and_then(Value::as_array) else { return Vec::new() };
    let mut out = Vec::new();
    for guild in guilds {
        if guild.get("unavailable").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let Some(id) = guild.get("id").and_then(Value::as_str) else { continue };
        let Some(raw) = guild.get("channels").and_then(Value::as_array) else { continue };
        let mut channels: Vec<crate::models::Channel> = raw
            .iter()
            .filter_map(|c| {
                let mut c = c.clone();
                if let Some(obj) = c.as_object_mut() {
                    obj.entry("guild_id").or_insert_with(|| Value::String(id.to_string()));
                }
                serde_json::from_value(c).ok()
            })
            .collect();
        channels.extend(parse_guild_threads(guild, id, None));
        if !channels.is_empty() {
            out.push((id.to_string(), channels));
        }
    }
    out
}

fn parse_initial_guild_stickers(guilds: Option<&Value>) -> Vec<(String, Vec<Sticker>)> {
    let Some(guilds) = guilds.and_then(Value::as_array) else { return Vec::new() };
    guilds
        .iter()
        .filter_map(|guild| {
            let id = guild.get("id").and_then(Value::as_str)?;
            let raw = guild.get("stickers").and_then(Value::as_array)?;
            Some((id.to_string(), raw.iter().filter_map(|s| serde_json::from_value(s.clone()).ok()).collect()))
        })
        .collect()
}

fn parse_read_state(value: Option<&Value>) -> Vec<ChannelReadState> {
    let items = match value {
        Some(Value::Array(items)) => items,
        Some(Value::Object(obj)) => match obj.get("entries") {
            Some(Value::Array(items)) => items,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    items
        .iter()
        .filter_map(|item| {
            let channel_id = item.get("id").and_then(Value::as_str)?;
            let last_message_id = match item.get("last_message_id") {
                Some(Value::String(id)) => id.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => return None,
            };
            if last_message_id.is_empty() || last_message_id == "0" {
                return None;
            }
            let mention_count = item.get("mention_count").and_then(Value::as_u64).unwrap_or(0) as u32;
            Some(ChannelReadState { channel_id: channel_id.to_string(), last_message_id, mention_count })
        })
        .collect()
}

fn parse_presence_list(value: Option<&Value>) -> Vec<Presence> {
    let Some(Value::Array(items)) = value else { return Vec::new() };
    items
        .iter()
        .filter_map(|item| match serde_json::from_value::<Presence>(item.clone()) {
            Ok(presence) => Some(presence),
            Err(error) => {
                tracing::debug!("ignoring malformed presence entry: {error}");
                None
            }
        })
        .collect()
}

fn parse_merged_presences(value: &Value) -> Vec<Presence> {
    if let Ok(merged) = serde_json::from_value::<MergedPresences>(value.clone()) {
        return merged.friends;
    }
    tracing::debug!("could not parse merged presences as a whole; parsing entries individually");
    parse_presence_list(value.get("friends"))
}

#[derive(Debug, Clone, Default)]
pub struct SessionPresence {
    pub status: Option<PresenceStatus>,
    pub activities: Vec<Activity>,
}

fn own_sessions(value: Option<&Value>) -> Option<SessionPresence> {
    let sessions = value?.as_array()?;
    let parse = |session: &Value| -> (Option<PresenceStatus>, Vec<Activity>) {
        let status = serde_json::from_value(session["status"].clone()).ok();
        let activities = session["activities"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|activity| serde_json::from_value::<Activity>(activity.clone()).ok())
            .collect();
        (status, activities)
    };
    if let Some(all) = sessions.iter().find(|session| session["session_id"].as_str() == Some("all")) {
        let (status, activities) = parse(all);
        return Some(SessionPresence { status, activities });
    }
    let mut merged = SessionPresence::default();
    for session in sessions {
        let (status, activities) = parse(session);
        merged.status = merged.status.or(status);
        for activity in activities {
            if !merged.activities.iter().any(|known| known.kind == activity.kind && known.name == activity.name) {
                merged.activities.push(activity);
            }
        }
    }
    Some(merged)
}

fn deduplicate_presences(presences: &mut Vec<Presence>) {
    let mut seen = std::collections::HashSet::new();
    presences.retain(|presence| seen.insert(presence.user.id.clone()));
}

#[derive(Default)]
struct ZlibStream {
    inflate: Option<flate2::Decompress>,
    buf: Vec<u8>,
}

impl ZlibStream {
    fn push(&mut self, chunk: &[u8]) -> Result<Option<String>, String> {
        self.buf.extend_from_slice(chunk);
        if !self.buf.ends_with(&[0, 0, 0xff, 0xff]) {
            return Ok(None);
        }
        let inflate = self.inflate.get_or_insert_with(|| flate2::Decompress::new(true));
        let mut out = Vec::with_capacity(self.buf.len() * 8);
        let mut input = &self.buf[..];
        loop {
            let before = inflate.total_in();
            inflate.decompress_vec(input, &mut out, flate2::FlushDecompress::Sync).map_err(|e| e.to_string())?;
            input = &input[(inflate.total_in() - before) as usize..];
            if input.is_empty() && out.len() < out.capacity() {
                break;
            }
            out.reserve(out.capacity().max(64 * 1024));
        }
        self.buf.clear();
        String::from_utf8(out).map(Some).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_recipient_emoji_and_user_updates() {
        use super::{parse_entity_dispatch, GatewayEvent};
        use serde_json::json;
        let user = json!({ "id": "2", "username": "ann", "discriminator": "0" });
        match parse_entity_dispatch("CHANNEL_RECIPIENT_REMOVE", &json!({ "channel_id": "c", "user": user })) {
            Some(GatewayEvent::ChannelRecipient { channel_id, user, added }) => assert_eq!((channel_id.as_str(), user.id.as_str(), added), ("c", "2", false)),
            other => panic!("{other:?}"),
        }
        match parse_entity_dispatch("MESSAGE_REACTION_REMOVE_EMOJI", &json!({ "channel_id": "c", "message_id": "m", "emoji": { "id": null, "name": "👍" } })) {
            Some(GatewayEvent::ReactionRemoveEmoji { emoji, .. }) => assert_eq!(emoji.name.as_deref(), Some("👍")),
            other => panic!("{other:?}"),
        }
        assert!(matches!(parse_entity_dispatch("USER_UPDATE", &user), Some(GatewayEvent::UserUpdate(u)) if u.username == "ann"));
    }

    #[test]
    fn passive_update_v2_carries_guild_voice_and_unreads() {
        use super::{parse_entity_dispatch, GatewayEvent};
        use serde_json::json;
        let data = json!({
            "guild_id": "g",
            "updated_channels": [{ "id": "c", "last_message_id": "9" }],
            "updated_voice_states": [{ "user_id": "u", "channel_id": "v", "session_id": "s" }],
            "removed_voice_states": ["gone"],
            "updated_members": [{ "user": { "id": "u", "username": "ann", "discriminator": "0" }, "roles": [] }],
        });
        match parse_entity_dispatch("PASSIVE_UPDATE_V2", &data) {
            Some(GatewayEvent::PassiveUpdate { guild_id, channels, voice_states, removed_voice_users, members, complete }) => {
                assert_eq!(guild_id, "g");
                assert_eq!(channels, [("c".to_string(), "9".to_string())]);
                assert_eq!(voice_states[0].guild_id.as_deref(), Some("g"));
                assert_eq!(removed_voice_users, ["gone"]);
                assert_eq!(members[0].user.id, "u");
                assert!(!complete);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn zlib_stream_inflates_across_frames_and_messages() {
        use flate2::{Compress, Compression, FlushCompress};
        let mut deflate = Compress::new(Compression::default(), true);
        let mut frame = |text: &str| {
            let mut out = Vec::with_capacity(text.len() + 64);
            deflate.compress_vec(text.as_bytes(), &mut out, FlushCompress::Sync).unwrap();
            out
        };
        let big = format!("{{\"op\":0,\"d\":\"{}\"}}", "x".repeat(300_000));
        let first = frame(&big);
        let second = frame("{\"op\":11}");
        let mut zlib = super::ZlibStream::default();
        let (a, b) = first.split_at(first.len() / 2);
        assert_eq!(zlib.push(a).unwrap(), None);
        assert_eq!(zlib.push(b).unwrap().as_deref(), Some(big.as_str()));
        assert_eq!(zlib.push(&second).unwrap().as_deref(), Some("{\"op\":11}"));
    }

    #[test]
    fn own_sessions_prefer_the_combined_session_and_otherwise_merge() {
        let combined = json!([
            { "session_id": "abc", "status": "online", "activities": [{ "type": 0, "name": "Celeste" }] },
            { "session_id": "all", "status": "dnd", "activities": [{ "type": 0, "name": "Celeste" }, { "type": 2, "name": "Spotify" }] }
        ]);
        let own = own_sessions(Some(&combined)).unwrap();
        assert_eq!(own.status, Some(PresenceStatus::Dnd));
        assert_eq!(own.activities.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Celeste", "Spotify"]);
        let separate = json!([
            { "session_id": "a", "status": "idle", "activities": [{ "type": 0, "name": "Celeste" }] },
            { "session_id": "b", "status": "online", "activities": [{ "type": 0, "name": "Celeste" }, { "type": 0, "name": "osu!" }] }
        ]);
        let own = own_sessions(Some(&separate)).unwrap();
        assert_eq!(own.status, Some(PresenceStatus::Idle));
        assert_eq!(own.activities.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Celeste", "osu!"]);
        assert!(own_sessions(Some(&json!({ "not": "a list" }))).is_none());
        assert!(own_sessions(None).is_none());
    }

    use super::*;

    #[test]
    fn identify_carries_runtime_properties_and_call_reaction_passive_capabilities() {
        let identify = Identify { token: "t", properties: ClientIdentity::current().gateway_properties(), capabilities: CAPABILITIES };
        let d = serde_json::to_value(&identify).unwrap();
        assert_eq!(d["capabilities"], 4096 | 8192 | 16384);
        assert_eq!(d["properties"]["browser"], "Rustcord");
        assert_eq!(d["properties"]["device"], "Rustcord");
        assert_eq!(d["properties"]["os"], ClientIdentity::current().runtime().os.as_str());
        let mut keys: Vec<&str> = d["properties"].as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["browser", "client_heartbeat_session_id", "client_launch_id", "device", "has_client_mods", "os", "release_channel"]);
    }

    fn user_json(id: &str) -> Value {
        json!({ "id": id, "username": "ada", "discriminator": "0", "avatar": null })
    }

    #[test]
    fn poll_votes_parse_both_directions() {
        let data = json!({ "channel_id": "c", "message_id": "m", "user_id": "u", "answer_id": 2, "guild_id": "g" });
        assert!(matches!(
            parse_entity_dispatch("MESSAGE_POLL_VOTE_ADD", &data),
            Some(GatewayEvent::PollVote { answer_id: 2, added: true, .. })
        ));
        assert!(matches!(parse_entity_dispatch("MESSAGE_POLL_VOTE_REMOVE", &data), Some(GatewayEvent::PollVote { added: false, .. })));
        assert!(parse_entity_dispatch("MESSAGE_POLL_VOTE_ADD", &json!({ "channel_id": "c" })).is_none());
    }

    #[test]
    fn ready_guild_stickers_keep_empty_lists_and_skip_guilds_without_the_field() {
        let guilds = json!([
            { "id": "a", "stickers": [{ "id": "1", "name": "wave", "format_type": 1 }] },
            { "id": "b", "stickers": [] },
            { "id": "c", "unavailable": true }
        ]);
        let parsed = parse_initial_guild_stickers(Some(&guilds));
        assert_eq!(parsed.iter().map(|(id, s)| (id.as_str(), s.len())).collect::<Vec<_>>(), [("a", 1), ("b", 0)]);
    }

    #[test]
    fn guild_settings_parse_in_both_ready_shapes() {
        let entry = json!({ "guild_id": "g", "muted": true, "message_notifications": 2, "channel_overrides": [] });
        let bare = parse_versioned_entries::<GuildSettings>(Some(&json!([entry.clone()])));
        let wrapped = parse_versioned_entries::<GuildSettings>(Some(&json!({ "version": 4, "entries": [entry] })));
        assert_eq!(bare.len(), 1);
        assert_eq!(wrapped.len(), 1);
        assert!(wrapped[0].muted);
        assert!(parse_versioned_entries::<GuildSettings>(None).is_empty());
    }

    #[test]
    fn bulk_delete_carries_every_id() {
        let event = parse_entity_dispatch("MESSAGE_DELETE_BULK", &json!({ "channel_id": "c", "ids": ["1", "2", "3"] }));
        match event {
            Some(GatewayEvent::MessageDeleteBulk { channel_id, ids }) => {
                assert_eq!(channel_id, "c");
                assert_eq!(ids, ["1", "2", "3"]);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn member_update_with_null_joined_at_still_parses() {
        let data = json!({ "guild_id": "g", "user": user_json("1"), "nick": "Countess", "roles": ["r"], "joined_at": null });
        match parse_entity_dispatch("GUILD_MEMBER_UPDATE", &data) {
            Some(GatewayEvent::GuildMemberUpsert { guild_id, member }) => {
                assert_eq!(guild_id, "g");
                assert_eq!(member.nick.as_deref(), Some("Countess"));
                assert_eq!(member.roles, ["r"]);
                assert!(member.joined_at.is_empty());
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn member_remove_takes_the_nested_user_id() {
        let data = json!({ "guild_id": "g", "user": user_json("7") });
        assert!(matches!(
            parse_entity_dispatch("GUILD_MEMBER_REMOVE", &data),
            Some(GatewayEvent::GuildMemberRemove { user_id, .. }) if user_id == "7"
        ));
    }

    #[test]
    fn role_update_parses_string_permissions() {
        let data = json!({ "guild_id": "g", "role": { "id": "r", "name": "Mods", "permissions": "1024", "position": 2, "color": 255 } });
        match parse_entity_dispatch("GUILD_ROLE_UPDATE", &data) {
            Some(GatewayEvent::GuildRoleUpsert { role, .. }) => {
                assert_eq!(role.permissions, 1024);
                assert_eq!(role.color, 255);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn role_delete_and_emoji_update_parse() {
        assert!(matches!(
            parse_entity_dispatch("GUILD_ROLE_DELETE", &json!({ "guild_id": "g", "role_id": "r" })),
            Some(GatewayEvent::GuildRoleDelete { role_id, .. }) if role_id == "r"
        ));
        let emojis = json!({ "guild_id": "g", "emojis": [{ "id": "e", "name": "blob", "animated": true }] });
        assert!(matches!(
            parse_entity_dispatch("GUILD_EMOJIS_UPDATE", &emojis),
            Some(GatewayEvent::GuildEmojisUpdate { emojis, .. }) if emojis.len() == 1 && emojis[0].animated
        ));
    }

    #[test]
    fn relationship_add_parses_and_unknown_types_are_skipped() {
        let friend = json!({ "id": "1", "type": 3, "user": user_json("1") });
        assert!(matches!(parse_entity_dispatch("RELATIONSHIP_ADD", &friend), Some(GatewayEvent::RelationshipAdd(_))));
        let implicit = json!({ "id": "1", "type": 5, "user": user_json("1") });
        assert!(parse_entity_dispatch("RELATIONSHIP_ADD", &implicit).is_none());
        assert!(matches!(
            parse_entity_dispatch("RELATIONSHIP_REMOVE", &json!({ "id": "1", "type": 1 })),
            Some(GatewayEvent::RelationshipRemove { user_id }) if user_id == "1"
        ));
        assert!(matches!(
            parse_entity_dispatch("RELATIONSHIP_UPDATE", &json!({ "id": "1", "type": 1, "nickname": "bestie" })),
            Some(GatewayEvent::RelationshipNickname { user_id, nickname: Some(nick) }) if user_id == "1" && nick == "bestie"
        ));
        assert!(matches!(
            parse_entity_dispatch("RELATIONSHIP_UPDATE", &json!({ "id": "1", "type": 1, "nickname": null })),
            Some(GatewayEvent::RelationshipNickname { nickname: None, .. })
        ));
    }

    #[test]
    fn voice_channel_start_times_read_seconds_or_iso_and_null_ends_the_call() {
        let info = json!({ "guild_id": "g", "channels": [
            { "id": "1", "voice_start_time": 1_767_225_600, "status": "ranked grind" },
            { "id": "2", "voice_start_time": "2026-01-01T00:10:00+00:00", "status": "" },
            { "id": "3" },
        ]});
        let Some(GatewayEvent::VoiceChannelInfo { guild_id, channels }) = parse_entity_dispatch("CHANNEL_INFO", &info) else { panic!("no channel info") };
        assert_eq!(guild_id, "g");
        assert_eq!(channels[0], VoiceChannelInfo { channel_id: "1".into(), started: Some(1_767_225_600), status: Some("ranked grind".into()) });
        assert_eq!(channels[1].started, Some(1_767_226_200));
        assert_eq!(channels[1].status, None);
        assert_eq!(channels[2].started, None);
        assert!(matches!(
            parse_entity_dispatch("VOICE_CHANNEL_START_TIME_UPDATE", &json!({ "id": "1", "guild_id": "g", "voice_start_time": null })),
            Some(GatewayEvent::VoiceChannelStart { started: None, .. })
        ));
    }

    fn ids(states: &[ChannelReadState]) -> Vec<(&str, &str)> {
        states.iter().map(|s| (s.channel_id.as_str(), s.last_message_id.as_str())).collect()
    }

    #[test]
    fn parses_a_bare_read_state_array() {
        let value = json!([{ "id": "1", "last_message_id": "100" }]);
        assert_eq!(ids(&parse_read_state(Some(&value))), [("1", "100")]);
    }

    #[test]
    fn parses_the_entries_wrapped_form() {
        let value = json!({ "entries": [{ "id": "2", "last_message_id": "200" }] });
        assert_eq!(ids(&parse_read_state(Some(&value))), [("2", "200")]);
    }

    #[test]
    fn accepts_a_numeric_last_message_id() {
        let value = json!([{ "id": "3", "last_message_id": 300 }]);
        assert_eq!(ids(&parse_read_state(Some(&value))), [("3", "300")]);
    }

    #[test]
    fn skips_entries_with_no_last_message() {
        let value = json!([
            { "id": "4" },
            { "id": "5", "last_message_id": null },
            { "id": "6", "last_message_id": "0" },
            { "id": "7", "last_message_id": "" },
            { "id": "8", "last_message_id": "800" },
        ]);
        assert_eq!(ids(&parse_read_state(Some(&value))), [("8", "800")]);
    }

    #[test]
    fn a_missing_or_unexpected_field_yields_nothing() {
        assert!(parse_read_state(None).is_empty());
        assert!(parse_read_state(Some(&json!("nonsense"))).is_empty());
        assert!(parse_read_state(Some(&json!({ "entries": 5 }))).is_empty());
    }

    #[test]
    fn guild_threads_take_the_guild_id_and_the_accounts_membership() {
        let sync = serde_json::json!({
            "guild_id": "g",
            "threads": [
                { "id": "t1", "type": 11, "parent_id": "c", "name": "Plans" },
                { "id": "t2", "type": 11, "parent_id": "c", "name": "Other" }
            ],
            "members": [ { "id": "t1", "user_id": "me", "flags": 1 } ]
        });
        let threads = parse_guild_threads(&sync, "g", sync.get("members"));
        assert_eq!(threads.len(), 2);
        assert!(threads.iter().all(|t| t.guild_id.as_deref() == Some("g")));
        assert!(threads[0].is_joined_thread());
        assert!(!threads[1].is_joined_thread());
    }

    #[test]
    fn ready_guilds_list_their_threads_with_their_channels() {
        let guilds = serde_json::json!([{
            "id": "g",
            "channels": [ { "id": "c", "type": 0, "name": "general" } ],
            "threads": [ { "id": "t1", "type": 11, "parent_id": "c", "name": "Plans", "member": { "flags": 1 } } ]
        }]);
        let seeded = parse_initial_guild_channels(Some(&guilds));
        let ids: Vec<&str> = seeded[0].1.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["c", "t1"]);
        assert!(seeded[0].1[1].is_joined_thread());
    }
}

