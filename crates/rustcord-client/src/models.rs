use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

pub type Snowflake = String;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct User {
    pub id: Snowflake,
    pub username: String,
    pub discriminator: String,
    #[serde(default, deserialize_with = "non_blank_string")]
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    #[serde(default)]
    pub bot: bool,
    #[serde(default)]
    pub primary_guild: Option<PrimaryGuild>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PrimaryGuild {
    pub identity_guild_id: Option<Snowflake>,
    #[serde(default)]
    pub identity_enabled: Option<bool>,
    pub tag: Option<String>,
    pub badge: Option<String>,
}

impl PrimaryGuild {
    pub fn visible_tag(&self) -> Option<&str> {
        if self.identity_enabled != Some(true) {
            return None;
        }
        self.tag.as_deref().filter(|t| !t.is_empty())
    }

    pub fn badge_url(&self, size: u32) -> Option<String> {
        let guild_id = self.identity_guild_id.as_deref()?;
        let badge = self.badge.as_deref()?;
        Some(format!("https://cdn.discordapp.com/guild-tag-badges/{guild_id}/{badge}.png?size={size}"))
    }
}

fn non_blank_string<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.filter(|s| !s.trim().is_empty()))
}

impl User {
    pub fn display_name(&self) -> &str {
        self.global_name.as_deref().unwrap_or(&self.username)
    }

    pub fn server_tag(&self) -> Option<&PrimaryGuild> {
        self.primary_guild.as_ref().filter(|g| g.visible_tag().is_some())
    }
}

#[cfg(test)]
mod guild_settings_tests {
    use super::*;

    #[test]
    fn overrides_parse_from_an_array_or_a_map() {
        let from_array: GuildSettings = serde_json::from_value(serde_json::json!({
            "guild_id": "g", "muted": false, "message_notifications": 1,
            "channel_overrides": [{ "channel_id": "c", "muted": true, "message_notifications": 3 }]
        }))
        .unwrap();
        assert!(from_array.channel_override("c").unwrap().muted);
        let from_map: GuildSettings = serde_json::from_value(serde_json::json!({
            "guild_id": null, "channel_overrides": { "d": { "muted": true } }
        }))
        .unwrap();
        assert_eq!(from_map.key(), "@me");
        assert_eq!(from_map.message_notifications, NOTIFY_INHERIT);
        assert_eq!(from_map.channel_override("d").unwrap().message_notifications, NOTIFY_INHERIT);
    }

    #[test]
    fn mute_patches_carry_a_config_only_when_muting() {
        let on = mute_fields(true, Some("2026-11-08T13:00:00+00:00".into()), 3600);
        assert_eq!(on["mute_config"]["selected_time_window"], 3600);
        let off = mute_fields(false, None, -1);
        assert!(off["mute_config"].is_null());
        let channel = channel_override_patch("c", mute_fields(true, None, -1));
        assert_eq!(channel["channel_overrides"]["c"]["muted"], true);
    }
}

#[cfg(test)]
mod sticker_tests {
    use super::*;

    fn gif_message(content: &str) -> Message {
        serde_json::from_value(serde_json::json!({
            "id": "1", "channel_id": "c", "author": { "id": "u", "username": "u", "discriminator": "0" },
            "content": content, "timestamp": "2026-01-01T00:00:00+00:00", "edited_timestamp": null,
            "embeds": [{ "type": "gifv", "url": "https://klipy.com/gifs/x", "video": { "url": "https://x/y.mp4" } }]
        }))
        .unwrap()
    }

    #[test]
    fn only_a_bare_gif_link_is_hidden() {
        assert!(gif_message("https://klipy.com/gifs/x").is_only_gif_link());
        assert!(gif_message(" https://klipy.com/gifs/x\n").is_only_gif_link());
        assert!(!gif_message("look https://klipy.com/gifs/x").is_only_gif_link());
        assert!(!gif_message("").is_only_gif_link());
    }

    #[test]
    fn a_message_without_stickers_still_parses() {
        let m: Message = serde_json::from_value(serde_json::json!({
            "id": "1", "channel_id": "c", "author": { "id": "u", "username": "u", "discriminator": "0" },
            "content": "hi", "timestamp": "2026-01-01T00:00:00+00:00", "edited_timestamp": null
        }))
        .unwrap();
        assert!(m.sticker_items.is_empty());
    }

    #[test]
    fn sticker_items_parse_from_a_message() {
        let m: Message = serde_json::from_value(serde_json::json!({
            "id": "1", "channel_id": "c", "author": { "id": "u", "username": "u", "discriminator": "0" },
            "content": "", "timestamp": "2026-01-01T00:00:00+00:00", "edited_timestamp": null,
            "sticker_items": [{ "id": "s", "name": "Wave", "format_type": 3 }]
        }))
        .unwrap();
        assert_eq!(m.sticker_items[0].format_type, STICKER_FORMAT_LOTTIE);
    }

    #[test]
    fn stickers_match_on_name_or_tags() {
        let s: Sticker = serde_json::from_value(serde_json::json!({ "id": "1", "name": "Wumpus Wave", "format_type": 1, "tags": "hello, hi" })).unwrap();
        assert!(s.available);
        assert!(s.matches(""));
        assert!(s.matches("wave"));
        assert!(s.matches("hello"));
        assert!(!s.matches("bye"));
    }

    #[test]
    fn a_gif_thumbnail_prefers_the_static_preview() {
        let g: Gif = serde_json::from_value(serde_json::json!({ "url": "https://tenor.com/x", "src": "a.gif", "gif_src": "b.gif", "preview": "c.png", "width": 1, "height": 1 })).unwrap();
        assert_eq!(g.thumbnail(), "c.png");
        let g: Gif = serde_json::from_value(serde_json::json!({ "url": "https://tenor.com/x", "src": "a.gif" })).unwrap();
        assert_eq!(g.thumbnail(), "a.gif");
    }
}

#[cfg(test)]
mod user_tests {
    use super::*;

    fn user(json: serde_json::Value) -> User {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_blank_display_name_falls_back_to_the_username() {
        let u = user(serde_json::json!({ "id": "1", "username": "olbiaphleet", "discriminator": "0", "global_name": "  ", "avatar": null }));
        assert_eq!(u.display_name(), "olbiaphleet");
        let u = user(serde_json::json!({ "id": "1", "username": "olbiaphleet", "discriminator": "0", "avatar": null }));
        assert_eq!(u.display_name(), "olbiaphleet");
    }

    #[test]
    fn server_tags_only_show_when_identity_is_enabled() {
        let tagged = |enabled: bool| {
            user(serde_json::json!({
                "id": "1", "username": "luna", "discriminator": "0", "avatar": null,
                "primary_guild": { "identity_guild_id": "9", "identity_enabled": enabled, "tag": "BCAN", "badge": "abc" }
            }))
        };
        assert_eq!(tagged(true).server_tag().and_then(|g| g.visible_tag()), Some("BCAN"));
        assert!(tagged(false).server_tag().is_none());
        assert_eq!(
            tagged(true).server_tag().and_then(|g| g.badge_url(16)).as_deref(),
            Some("https://cdn.discordapp.com/guild-tag-badges/9/abc.png?size=16")
        );
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Guild {
    pub id: Snowflake,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub unavailable: bool,
    #[serde(default)]
    pub owner_id: Option<Snowflake>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct AuditLog {
    #[serde(default)]
    pub audit_log_entries: Vec<AuditLogEntry>,
    #[serde(default)]
    pub users: Vec<User>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuditLogEntry {
    pub id: Snowflake,
    #[serde(default)]
    pub user_id: Option<Snowflake>,
    #[serde(default)]
    pub target_id: Option<Snowflake>,
    pub action_type: u32,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub changes: Vec<AuditLogChange>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuditLogChange {
    pub key: String,
}

impl AuditLogEntry {
    pub fn action_label(&self) -> String {
        let label = match self.action_type {
            1 => "Updated the server",
            10 => "Created a channel",
            11 => "Updated a channel",
            12 => "Deleted a channel",
            13 => "Created channel permissions",
            14 => "Updated channel permissions",
            15 => "Deleted channel permissions",
            20 => "Kicked a member",
            21 => "Pruned members",
            22 => "Banned a member",
            23 => "Unbanned a member",
            24 => "Updated a member",
            25 => "Updated a member's roles",
            26 => "Moved a member",
            27 => "Disconnected a member",
            28 => "Added a bot",
            30 => "Created a role",
            31 => "Updated a role",
            32 => "Deleted a role",
            40 => "Created an invite",
            41 => "Updated an invite",
            42 => "Deleted an invite",
            50 => "Created a webhook",
            51 => "Updated a webhook",
            52 => "Deleted a webhook",
            60 => "Created an emoji",
            61 => "Updated an emoji",
            62 => "Deleted an emoji",
            72 => "Deleted a message",
            73 => "Bulk deleted messages",
            74 => "Pinned a message",
            75 => "Unpinned a message",
            80 => "Added an integration",
            81 => "Updated an integration",
            82 => "Removed an integration",
            90 => "Created a sticker",
            91 => "Updated a sticker",
            92 => "Deleted a sticker",
            100 => "Created an event",
            101 => "Updated an event",
            102 => "Deleted an event",
            110 => "Created a thread",
            111 => "Updated a thread",
            112 => "Deleted a thread",
            140 => "Created an AutoMod rule",
            141 => "Updated an AutoMod rule",
            142 => "Deleted an AutoMod rule",
            143 => "AutoMod blocked a message",
            144 => "AutoMod flagged a message",
            145 => "AutoMod timed out a member",
            other => return format!("Action {other}"),
        };
        label.to_string()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Ban {
    pub user: User,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Invite {
    pub code: String,
    #[serde(default)]
    pub guild: Option<InviteGuild>,
    #[serde(default)]
    pub channel: Option<InviteChannel>,
    #[serde(default)]
    pub approximate_member_count: Option<u64>,
    #[serde(default)]
    pub approximate_presence_count: Option<u64>,
    #[serde(default)]
    pub inviter: Option<User>,
    #[serde(default)]
    pub uses: Option<u32>,
    #[serde(default)]
    pub max_uses: Option<u32>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InviteGuild {
    pub id: Snowflake,
    pub name: String,
    pub icon: Option<String>,
}

impl InviteGuild {
    pub fn to_guild(&self) -> Guild {
        Guild { id: self.id.clone(), name: self.name.clone(), icon: self.icon.clone(), unavailable: false, owner_id: None }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InviteChannel {
    pub id: Snowflake,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub kind: ChannelType,
}

impl InviteChannel {
    pub fn is_voice(&self) -> bool {
        matches!(self.kind, ChannelType::GuildVoice | ChannelType::GuildStageVoice)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Emoji {
    pub id: Snowflake,
    pub name: String,
    #[serde(default)]
    pub animated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelType {
    GuildText,
    Dm,
    GuildVoice,
    GroupDm,
    GuildCategory,
    GuildAnnouncement,
    GuildAnnouncementThread,
    GuildPublicThread,
    GuildPrivateThread,
    GuildStageVoice,
    GuildDirectory,
    GuildForum,
    GuildMedia,
    Unknown(u8),
}

impl<'de> Deserialize<'de> for ChannelType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match u8::deserialize(deserializer)? {
            0 => ChannelType::GuildText,
            1 => ChannelType::Dm,
            2 => ChannelType::GuildVoice,
            3 => ChannelType::GroupDm,
            4 => ChannelType::GuildCategory,
            5 => ChannelType::GuildAnnouncement,
            10 => ChannelType::GuildAnnouncementThread,
            11 => ChannelType::GuildPublicThread,
            12 => ChannelType::GuildPrivateThread,
            13 => ChannelType::GuildStageVoice,
            14 => ChannelType::GuildDirectory,
            15 => ChannelType::GuildForum,
            16 => ChannelType::GuildMedia,
            other => ChannelType::Unknown(other),
        })
    }
}

impl Serialize for ChannelType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value: u8 = match self {
            ChannelType::GuildText => 0,
            ChannelType::Dm => 1,
            ChannelType::GuildVoice => 2,
            ChannelType::GroupDm => 3,
            ChannelType::GuildCategory => 4,
            ChannelType::GuildAnnouncement => 5,
            ChannelType::GuildAnnouncementThread => 10,
            ChannelType::GuildPublicThread => 11,
            ChannelType::GuildPrivateThread => 12,
            ChannelType::GuildStageVoice => 13,
            ChannelType::GuildDirectory => 14,
            ChannelType::GuildForum => 15,
            ChannelType::GuildMedia => 16,
            ChannelType::Unknown(other) => *other,
        };
        value.serialize(serializer)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VoiceState {
    pub guild_id: Option<Snowflake>,
    pub channel_id: Option<Snowflake>,
    pub user_id: Snowflake,
    pub session_id: String,
    #[serde(default)]
    pub self_mute: bool,
    #[serde(default)]
    pub self_deaf: bool,
    #[serde(default)]
    pub self_stream: Option<bool>,
    #[serde(default)]
    pub self_video: bool,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub deaf: bool,
    #[serde(default)]
    pub member: Option<VoiceStateMember>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SoundboardSound {
    pub sound_id: Snowflake,
    pub name: String,
    #[serde(default)]
    pub guild_id: Option<Snowflake>,
    #[serde(default = "full_volume")]
    pub volume: f32,
    #[serde(default)]
    pub emoji_id: Option<Snowflake>,
    #[serde(default)]
    pub emoji_name: Option<String>,
    #[serde(default = "available")]
    pub available: bool,
}

fn full_volume() -> f32 {
    1.0
}

fn available() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VoiceStateMember {
    pub nick: Option<String>,
    pub user: Option<User>,
}

impl VoiceState {
    pub fn display_name(&self) -> String {
        if let Some(member) = &self.member {
            if let Some(nick) = &member.nick {
                return nick.clone();
            }
            if let Some(user) = &member.user {
                return user.global_name.clone().unwrap_or_else(|| user.username.clone());
            }
        }
        self.user_id.clone()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Channel {
    pub id: Snowflake,
    #[serde(rename = "type")]
    pub kind: ChannelType,
    pub guild_id: Option<Snowflake>,
    pub name: Option<String>,
    pub topic: Option<String>,
    pub position: Option<i32>,
    pub parent_id: Option<Snowflake>,
    #[serde(default)]
    pub recipients: Vec<User>,
    pub last_message_id: Option<Snowflake>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub permission_overwrites: Vec<PermissionOverwrite>,
    #[serde(flatten)]
    pub thread: ThreadFields,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_limit: Option<u32>,
    #[serde(flatten)]
    pub forum: ForumFields,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_per_user: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_message_request: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_spam: bool,
}

pub const CHANNEL_FLAG_PINNED: u64 = 1 << 1;
pub const CHANNEL_FLAG_REQUIRE_TAG: u64 = 1 << 4;
pub const FORUM_SORT_CREATION_DATE: u8 = 1;

fn is_zero(value: &u64) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct ForumTag {
    pub id: Snowflake,
    pub name: String,
    #[serde(default)]
    pub moderated: bool,
    #[serde(default)]
    pub emoji_id: Option<Snowflake>,
    #[serde(default)]
    pub emoji_name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct DefaultReaction {
    #[serde(default)]
    pub emoji_id: Option<Snowflake>,
    #[serde(default)]
    pub emoji_name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ForumFields {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub available_tags: Vec<ForumTag>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applied_tags: Vec<Snowflake>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub flags: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_sort_order: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_reaction_emoji: Option<DefaultReaction>,
}

impl Channel {
    pub fn is_thread(&self) -> bool {
        matches!(self.kind, ChannelType::GuildAnnouncementThread | ChannelType::GuildPublicThread | ChannelType::GuildPrivateThread)
    }

    pub fn is_joined_thread(&self) -> bool {
        self.is_thread() && self.thread.member.is_some()
    }

    pub fn is_forum(&self) -> bool {
        matches!(self.kind, ChannelType::GuildForum | ChannelType::GuildMedia)
    }

    pub fn is_pinned_post(&self) -> bool {
        self.forum.flags & CHANNEL_FLAG_PINNED != 0
    }

    pub fn voice_capacity(&self) -> Option<u32> {
        self.user_limit.filter(|&limit| limit > 0)
    }

    pub fn is_archived_thread(&self) -> bool {
        self.thread.thread_metadata.as_ref().is_some_and(|meta| meta.archived)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ThreadFields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_metadata: Option<ThreadMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<Snowflake>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<ThreadMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_auto_archive_duration: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ThreadMetadata {
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub auto_archive_duration: Option<u32>,
    #[serde(default)]
    pub archive_timestamp: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ThreadMember {
    #[serde(default)]
    pub join_timestamp: Option<String>,
    #[serde(default)]
    pub flags: u64,
    #[serde(default)]
    pub muted: bool,
}

fn deserialize_permissions_bits<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrInt {
        String(String),
        Int(u64),
    }
    match StringOrInt::deserialize(deserializer)? {
        StringOrInt::String(s) => s.parse().map_err(serde::de::Error::custom),
        StringOrInt::Int(n) => Ok(n),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteKind {
    Role,
    Member,
}

impl<'de> Deserialize<'de> for OverwriteKind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match u8::deserialize(deserializer)? {
            0 => OverwriteKind::Role,
            _ => OverwriteKind::Member,
        })
    }
}

impl Serialize for OverwriteKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value: u8 = match self {
            OverwriteKind::Role => 0,
            OverwriteKind::Member => 1,
        };
        value.serialize(serializer)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PermissionOverwrite {
    pub id: Snowflake,
    #[serde(rename = "type")]
    pub kind: OverwriteKind,
    #[serde(deserialize_with = "deserialize_permissions_bits")]
    pub allow: u64,
    #[serde(deserialize_with = "deserialize_permissions_bits")]
    pub deny: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Role {
    pub id: Snowflake,
    pub name: String,
    #[serde(deserialize_with = "deserialize_permissions_bits")]
    pub permissions: u64,
    pub position: i32,
    #[serde(default)]
    pub color: u32,
    #[serde(default)]
    pub managed: bool,
    #[serde(default)]
    pub hoist: bool,
    #[serde(default)]
    pub mentionable: bool,
}

impl Role {
    pub fn rgba(&self) -> Option<[f32; 4]> {
        if self.color == 0 {
            return None;
        }
        let c = self.color;
        Some([
            ((c >> 16) & 255) as f32 / 255.0,
            ((c >> 8) & 255) as f32 / 255.0,
            (c & 255) as f32 / 255.0,
            1.0,
        ])
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GuildMember {
    pub user: User,
    pub nick: Option<String>,
    #[serde(default)]
    pub roles: Vec<Snowflake>,
    pub joined_at: String,
    #[serde(default)]
    pub communication_disabled_until: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SelfGuildMember {
    #[serde(default)]
    pub roles: Vec<Snowflake>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ReactionEmoji {
    pub id: Option<Snowflake>,
    pub name: Option<String>,
    #[serde(default)]
    pub animated: bool,
}

impl ReactionEmoji {
    pub fn key(&self) -> String {
        match (&self.id, &self.name) {
            (Some(id), Some(name)) => format!("{name}:{id}"),
            (Some(id), None) => format!(":{id}"),
            (None, Some(name)) => name.clone(),
            (None, None) => String::new(),
        }
    }

    pub fn reaction_path(&self) -> String {
        match &self.id {
            Some(id) => format!("{}:{}", self.name.as_deref().unwrap_or("_"), id),
            None => self.name.clone().unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Reaction {
    pub emoji: ReactionEmoji,
    pub count: u32,
    #[serde(default)]
    pub me: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PartialMember {
    pub nick: Option<String>,
    #[serde(default)]
    pub roles: Vec<Snowflake>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Message {
    pub id: Snowflake,
    pub channel_id: Snowflake,
    pub guild_id: Option<Snowflake>,
    pub author: User,
    #[serde(default)]
    pub member: Option<PartialMember>,
    pub content: String,
    pub timestamp: String,
    pub edited_timestamp: Option<String>,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub mentions: Vec<User>,
    #[serde(default)]
    pub referenced_message: Option<Box<Message>>,
    #[serde(default, deserialize_with = "lenient_embeds")]
    pub embeds: Vec<Embed>,
    #[serde(rename = "type", default)]
    pub kind: u8,
    #[serde(default)]
    pub call: Option<CallInfo>,
    #[serde(default)]
    pub webhook_id: Option<Snowflake>,
    #[serde(default)]
    pub message_reference: Option<MessageReference>,
    #[serde(default)]
    pub sticker_items: Vec<StickerItem>,
    #[serde(default)]
    pub poll: Option<Poll>,
    #[serde(default)]
    pub flags: u64,
    #[serde(default)]
    pub message_snapshots: Vec<MessageSnapshot>,
    #[serde(default)]
    pub thread: Option<Box<Channel>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<Snowflake>,
    #[serde(default, deserialize_with = "lenient_components", skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
}

pub const MESSAGE_FLAG_EPHEMERAL: u64 = 1 << 6;
pub const MESSAGE_FLAG_LOADING: u64 = 1 << 7;

pub mod component_kind {
    pub const ACTION_ROW: u8 = 1;
    pub const BUTTON: u8 = 2;
    pub const STRING_SELECT: u8 = 3;
    pub const TEXT_INPUT: u8 = 4;
    pub const USER_SELECT: u8 = 5;
    pub const ROLE_SELECT: u8 = 6;
    pub const MENTIONABLE_SELECT: u8 = 7;
    pub const CHANNEL_SELECT: u8 = 8;
    pub const SECTION: u8 = 9;
    pub const TEXT_DISPLAY: u8 = 10;
    pub const THUMBNAIL: u8 = 11;
    pub const MEDIA_GALLERY: u8 = 12;
    pub const FILE: u8 = 13;
    pub const SEPARATOR: u8 = 14;
    pub const CONTAINER: u8 = 17;
    pub const LABEL: u8 = 18;
}

pub mod button_style {
    pub const PRIMARY: u8 = 1;
    pub const SECONDARY: u8 = 2;
    pub const SUCCESS: u8 = 3;
    pub const DANGER: u8 = 4;
    pub const LINK: u8 = 5;
    pub const PREMIUM: u8 = 6;
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct ComponentEmoji {
    #[serde(default)]
    pub id: Option<Snowflake>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub animated: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct SelectOption {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub emoji: Option<ComponentEmoji>,
    #[serde(default)]
    pub default: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct UnfurledMedia {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct GalleryItem {
    pub media: UnfurledMedia,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub spoiler: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct Component {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<ComponentEmoji>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sku_id: Option<Snowflake>,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<SelectOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<UnfurledMedia>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<UnfurledMedia>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<GalleryItem>,
    #[serde(default, deserialize_with = "lenient_components", skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory: Option<Box<Component>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component: Option<Box<Component>>,
}

impl Component {
    pub fn is_interactive(&self) -> bool {
        use component_kind::*;
        match self.kind {
            BUTTON => self.style != Some(button_style::LINK) && self.style != Some(button_style::PREMIUM),
            STRING_SELECT | USER_SELECT | ROLE_SELECT | MENTIONABLE_SELECT | CHANNEL_SELECT => true,
            _ => false,
        }
    }
}

fn lenient_components<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Component>, D::Error> {
    let raw = Option::<Vec<serde_json::Value>>::deserialize(deserializer)?.unwrap_or_default();
    Ok(raw.into_iter().filter_map(|value| serde_json::from_value(value).ok()).collect())
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MessageSnapshot {
    pub message: SnapshotMessage,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SnapshotMessage {
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub edited_timestamp: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default, deserialize_with = "lenient_embeds")]
    pub embeds: Vec<Embed>,
    #[serde(default)]
    pub sticker_items: Vec<StickerItem>,
    #[serde(default)]
    pub flags: u64,
}

impl SnapshotMessage {
    pub fn is_voice_message(&self) -> bool {
        self.flags & crate::voice_message::FLAG_IS_VOICE_MESSAGE != 0
    }
}

pub const MESSAGE_REFERENCE_FORWARD: u8 = 1;

impl Message {
    pub fn is_voice_message(&self) -> bool {
        self.flags & crate::voice_message::FLAG_IS_VOICE_MESSAGE != 0
    }

    pub fn forwarded(&self) -> Option<&SnapshotMessage> {
        let reference = self.message_reference.as_ref()?;
        if reference.kind != MESSAGE_REFERENCE_FORWARD {
            return None;
        }
        self.message_snapshots.first().map(|snapshot| &snapshot.message)
    }

    pub fn is_only_gif_link(&self) -> bool {
        let content = self.content.trim();
        !content.is_empty()
            && self
                .embeds
                .iter()
                .any(|e| e.kind.as_deref() == Some("gifv") && e.url.as_deref() == Some(content))
    }
}

pub const NOTIFY_ALL: u8 = 0;
pub const NOTIFY_MENTIONS: u8 = 1;
pub const NOTIFY_NOTHING: u8 = 2;
pub const NOTIFY_INHERIT: u8 = 3;

fn inherit_notifications() -> u8 {
    NOTIFY_INHERIT
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct MuteConfig {
    #[serde(default)]
    pub end_time: Option<String>,
    #[serde(default)]
    pub selected_time_window: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChannelOverride {
    pub channel_id: Snowflake,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub mute_config: Option<MuteConfig>,
    #[serde(default = "inherit_notifications")]
    pub message_notifications: u8,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GuildSettings {
    #[serde(default)]
    pub guild_id: Option<Snowflake>,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub mute_config: Option<MuteConfig>,
    #[serde(default = "inherit_notifications")]
    pub message_notifications: u8,
    #[serde(default, deserialize_with = "lenient_overrides")]
    pub channel_overrides: Vec<ChannelOverride>,
}

impl GuildSettings {
    pub fn key(&self) -> &str {
        self.guild_id.as_deref().unwrap_or("@me")
    }

    pub fn channel_override(&self, channel_id: &str) -> Option<&ChannelOverride> {
        self.channel_overrides.iter().find(|o| o.channel_id == channel_id)
    }
}

fn lenient_overrides<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<ChannelOverride>, D::Error> {
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    let entries: Vec<serde_json::Value> = match raw {
        Some(serde_json::Value::Array(items)) => items,
        Some(serde_json::Value::Object(map)) => map
            .into_iter()
            .map(|(channel_id, mut entry)| {
                if let Some(obj) = entry.as_object_mut() {
                    obj.entry("channel_id").or_insert(serde_json::Value::String(channel_id));
                }
                entry
            })
            .collect(),
        _ => Vec::new(),
    };
    Ok(entries.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

pub fn mute_fields(muted: bool, end_time: Option<String>, window_secs: i64) -> serde_json::Value {
    let config = muted.then(|| serde_json::json!({ "selected_time_window": window_secs, "end_time": end_time }));
    serde_json::json!({ "muted": muted, "mute_config": config })
}

pub fn channel_override_patch(channel_id: &str, fields: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "channel_overrides": { channel_id: fields } })
}

pub const STICKER_FORMAT_LOTTIE: u8 = 3;
pub const STICKER_FORMAT_GIF: u8 = 4;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StickerItem {
    pub id: Snowflake,
    pub name: String,
    #[serde(default)]
    pub format_type: u8,
}

fn available_by_default() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Sticker {
    pub id: Snowflake,
    pub name: String,
    #[serde(default)]
    pub format_type: u8,
    #[serde(default)]
    pub tags: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "available_by_default")]
    pub available: bool,
}

impl Sticker {
    pub fn matches(&self, filter: &str) -> bool {
        filter.is_empty()
            || self.name.to_lowercase().contains(filter)
            || self.tags.as_deref().is_some_and(|t| t.to_lowercase().contains(filter))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StickerPack {
    pub id: Snowflake,
    pub name: String,
    #[serde(default)]
    pub stickers: Vec<Sticker>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct PollMedia {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub emoji: Option<ReactionEmoji>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct PollAnswer {
    pub answer_id: u32,
    #[serde(default)]
    pub poll_media: PollMedia,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct PollAnswerCount {
    pub id: u32,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub me_voted: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct PollResults {
    #[serde(default)]
    pub is_finalized: bool,
    #[serde(default)]
    pub answer_counts: Vec<PollAnswerCount>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Poll {
    pub question: PollMedia,
    #[serde(default)]
    pub answers: Vec<PollAnswer>,
    #[serde(default)]
    pub expiry: Option<String>,
    #[serde(default)]
    pub allow_multiselect: bool,
    #[serde(default)]
    pub results: Option<PollResults>,
}

impl Poll {
    pub fn count(&self, answer_id: u32) -> PollAnswerCount {
        self.results
            .as_ref()
            .and_then(|r| r.answer_counts.iter().find(|c| c.id == answer_id).cloned())
            .unwrap_or(PollAnswerCount { id: answer_id, ..Default::default() })
    }

    pub fn total_votes(&self) -> u32 {
        self.results.as_ref().map_or(0, |r| r.answer_counts.iter().map(|c| c.count).sum())
    }

    pub fn my_votes(&self) -> Vec<u32> {
        self.results.as_ref().map_or_else(Vec::new, |r| r.answer_counts.iter().filter(|c| c.me_voted).map(|c| c.id).collect())
    }

    pub fn is_finalized(&self) -> bool {
        self.results.as_ref().is_some_and(|r| r.is_finalized)
    }

    pub fn expires_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        let expiry = self.expiry.as_deref()?;
        chrono::DateTime::parse_from_rfc3339(expiry).ok().map(|t| t.with_timezone(&chrono::Utc))
    }

    pub fn is_closed(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.is_finalized() || self.expires_at().is_some_and(|t| t <= now)
    }

    pub fn apply_vote(&mut self, answer_id: u32, is_me: bool, added: bool) {
        let results = self.results.get_or_insert_with(Default::default);
        let index = match results.answer_counts.iter().position(|c| c.id == answer_id) {
            Some(index) => index,
            None => {
                results.answer_counts.push(PollAnswerCount { id: answer_id, ..Default::default() });
                results.answer_counts.len() - 1
            }
        };
        let entry = &mut results.answer_counts[index];
        if added {
            if is_me && entry.me_voted {
                return;
            }
            entry.count += 1;
        } else {
            if is_me && !entry.me_voted {
                return;
            }
            entry.count = entry.count.saturating_sub(1);
        }
        if is_me {
            entry.me_voted = added;
        }
    }
}

pub const POLL_DURATIONS_HOURS: [(u32, &str); 7] =
    [(1, "1 hour"), (4, "4 hours"), (8, "8 hours"), (24, "24 hours"), (72, "3 days"), (168, "1 week"), (336, "2 weeks")];

pub fn poll_create_payload(question: &str, answers: &[String], duration_hours: u32, allow_multiselect: bool) -> serde_json::Value {
    serde_json::json!({
        "question": { "text": question.trim() },
        "answers": answers
            .iter()
            .map(|a| a.trim())
            .filter(|a| !a.is_empty())
            .map(|text| serde_json::json!({ "poll_media": { "text": text } }))
            .collect::<Vec<_>>(),
        "duration": duration_hours,
        "allow_multiselect": allow_multiselect,
        "layout_type": 1,
    })
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Gif {
    pub url: String,
    pub src: String,
    #[serde(default)]
    pub gif_src: Option<String>,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
}

impl Gif {
    pub fn thumbnail(&self) -> &str {
        self.preview.as_deref().or(self.gif_src.as_deref()).unwrap_or(&self.src)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MessageReference {
    #[serde(rename = "type", default)]
    pub kind: u8,
    pub message_id: Option<Snowflake>,
    pub channel_id: Option<Snowflake>,
    pub guild_id: Option<Snowflake>,
}

fn lenient_embeds<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Embed>, D::Error> {
    let raw = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(raw.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Embed {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub color: Option<u32>,
    pub timestamp: Option<String>,
    pub footer: Option<EmbedText>,
    pub image: Option<EmbedMedia>,
    pub thumbnail: Option<EmbedMedia>,
    pub video: Option<EmbedMedia>,
    pub provider: Option<EmbedText>,
    pub author: Option<EmbedText>,
    #[serde(default)]
    pub fields: Vec<EmbedField>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EmbedText {
    #[serde(alias = "name", default)]
    pub text: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EmbedMedia {
    #[serde(default)]
    pub url: String,
    pub proxy_url: Option<String>,
}

impl EmbedMedia {
    pub fn best_url(&self) -> &str {
        self.proxy_url.as_deref().filter(|u| !u.is_empty()).unwrap_or(&self.url)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EmbedField {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub inline: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CallInfo {
    #[serde(default)]
    pub participants: Vec<Snowflake>,
    pub ended_timestamp: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize_repr, Serialize_repr)]
#[repr(u8)]
pub enum RelationshipType {
    Friend = 1,
    Blocked = 2,
    IncomingRequest = 3,
    OutgoingRequest = 4,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Relationship {
    pub id: Snowflake,
    #[serde(rename = "type")]
    pub kind: RelationshipType,
    pub user: User,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub nickname: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Badge {
    pub description: String,
    pub icon_url: String,
}

#[derive(Debug, Clone, Default)]
pub struct UserProfile {
    pub bio: Option<String>,
    pub banner_url: Option<String>,
    pub badges: Vec<Badge>,
    pub mutual_guild_ids: Vec<String>,
    pub mutual_friends: Vec<User>,
}

impl UserProfile {
    pub fn from_value(v: &serde_json::Value) -> Self {
        let str_of = |x: &serde_json::Value| x.as_str().filter(|s| !s.is_empty()).map(str::to_string);
        let user = &v["user"];
        let banner_url = str_of(&user["banner"]).map(|hash| {
            let ext = if hash.starts_with("a_") { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/banners/{}/{hash}.{ext}?size=480", user["id"].as_str().unwrap_or_default())
        });
        let badges = v["badges"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| {
                Some(Badge {
                    description: b["description"].as_str().unwrap_or_default().to_string(),
                    icon_url: format!("https://cdn.discordapp.com/badge-icons/{}.png", b["icon"].as_str()?),
                })
            })
            .collect();
        let mutual_guild_ids =
            v["mutual_guilds"].as_array().into_iter().flatten().filter_map(|g| str_of(&g["id"])).collect();
        let mutual_friends = v["mutual_friends"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|u| serde_json::from_value(u.clone()).ok())
            .collect();
        Self {
            bio: str_of(&v["user_profile"]["bio"]).or_else(|| str_of(&user["bio"])),
            banner_url,
            badges,
            mutual_guild_ids,
            mutual_friends,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PresenceStatus {
    Online,
    Idle,
    Dnd,
    Offline,
    Invisible,
}

impl Default for PresenceStatus {
    fn default() -> Self {
        Self::Offline
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
pub struct ClientStatus {
    pub desktop: Option<PresenceStatus>,
    pub mobile: Option<PresenceStatus>,
    pub web: Option<PresenceStatus>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Presence {
    pub user: PartialUser,
    #[serde(default)]
    pub status: PresenceStatus,
    #[serde(default)]
    pub client_status: ClientStatus,
    #[serde(default)]
    pub activities: Vec<Activity>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Activity {
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: u8,
    pub details: Option<String>,
    pub state: Option<String>,
    pub application_id: Option<String>,
    #[serde(default)]
    pub assets: Option<ActivityAssets>,
    #[serde(default)]
    pub emoji: Option<ActivityEmoji>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ActivityEmoji {
    pub name: Option<String>,
    pub id: Option<Snowflake>,
    #[serde(default)]
    pub animated: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ActivityAssets {
    pub large_image: Option<String>,
    pub large_text: Option<String>,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
}

pub fn activity_image_url(application_id: Option<&str>, key: &str) -> Option<String> {
    if let Some(rest) = key.strip_prefix("mp:") {
        return Some(format!("https://media.discordapp.net/{rest}"));
    }
    if let Some(id) = key.strip_prefix("spotify:") {
        return Some(format!("https://i.scdn.co/image/{id}"));
    }
    if key.starts_with("http") {
        return Some(key.to_string());
    }
    key.chars().all(|c| c.is_ascii_digit()).then_some(())?;
    Some(format!("https://cdn.discordapp.com/app-assets/{}/{key}.png", application_id?))
}

impl Activity {
    pub fn summary_title(&self) -> String {
        self.summary().split(" - ").next().unwrap_or_default().to_string()
    }

    pub fn large_image_url(&self) -> Option<String> {
        let key = self.assets.as_ref()?.large_image.as_deref()?;
        activity_image_url(self.application_id.as_deref(), key)
    }

    pub fn summary(&self) -> String {
        if self.kind == 4 {
            return self.state.clone().unwrap_or_default();
        }
        let verb = match self.kind {
            1 => "Streaming",
            2 => "Listening to",
            3 => "Watching",
            5 => "Competing in",
            _ => "Playing",
        };
        let mut out = format!("{verb} {}", self.name);
        for extra in [&self.details, &self.state].into_iter().flatten() {
            out.push_str(" - ");
            out.push_str(extra);
        }
        out
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PartialUser {
    pub id: Snowflake,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MergedPresences {
    #[serde(default)]
    pub friends: Vec<Presence>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Attachment {
    pub id: Snowflake,
    pub filename: String,
    pub url: String,
    pub size: u64,
    pub content_type: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub duration_secs: Option<f64>,
    #[serde(default)]
    pub waveform: Option<String>,
}

#[cfg(test)]
mod forward_tests {
    use super::*;

    fn message(extra: serde_json::Value) -> Message {
        let mut value = serde_json::json!({
            "id": "2", "channel_id": "9", "content": "", "timestamp": "2026-11-08T12:00:00+00:00",
            "edited_timestamp": null, "author": { "id": "1", "username": "luna", "discriminator": "0" }
        });
        value.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_forward_exposes_its_snapshot() {
        let msg = message(serde_json::json!({
            "message_reference": { "type": 1, "channel_id": "5", "message_id": "4" },
            "message_snapshots": [{ "message": { "content": "hello", "timestamp": "2026-11-07T10:00:00+00:00", "attachments": [], "embeds": [{ "bogus": true, "type": 3 }], "flags": 8192 } }]
        }));
        let snapshot = msg.forwarded().expect("forward");
        assert_eq!(snapshot.content, "hello");
        assert!(snapshot.is_voice_message());
    }

    #[test]
    fn a_reply_is_not_a_forward() {
        let msg = message(serde_json::json!({ "message_reference": { "channel_id": "5", "message_id": "4" } }));
        assert!(msg.forwarded().is_none());
        assert!(!msg.is_voice_message());
    }

    #[test]
    fn voice_message_attachments_carry_duration_and_waveform() {
        let msg = message(serde_json::json!({
            "flags": 8192,
            "attachments": [{ "id": "3", "filename": "voice-message.ogg", "url": "u", "size": 10, "content_type": "audio/ogg", "duration_secs": 4.5, "waveform": "AAD/" }]
        }));
        assert!(msg.is_voice_message());
        assert_eq!(msg.attachments[0].duration_secs, Some(4.5));
        assert_eq!(msg.attachments[0].waveform.as_deref(), Some("AAD/"));
    }
}

#[cfg(test)]
mod poll_tests {
    use super::*;

    fn poll() -> Poll {
        serde_json::from_value(serde_json::json!({
            "question": { "text": "lunch?" },
            "answers": [
                { "answer_id": 1, "poll_media": { "text": "pizza" } },
                { "answer_id": 2, "poll_media": { "text": "sushi", "emoji": { "id": null, "name": "\u{1F363}" } } }
            ],
            "expiry": "2026-11-09T12:00:00.000000+00:00",
            "allow_multiselect": false,
            "layout_type": 1,
            "results": { "is_finalized": false, "answer_counts": [{ "id": 1, "count": 3, "me_voted": true }] }
        }))
        .unwrap()
    }

    #[test]
    fn a_poll_parses_with_partial_results() {
        let poll = poll();
        assert_eq!(poll.total_votes(), 3);
        assert_eq!(poll.my_votes(), [1]);
        assert_eq!(poll.count(2), PollAnswerCount { id: 2, count: 0, me_voted: false });
        assert_eq!(poll.answers[1].poll_media.emoji.as_ref().and_then(|e| e.name.as_deref()), Some("\u{1F363}"));
    }

    #[test]
    fn votes_move_counts_and_my_flag() {
        let mut poll = poll();
        poll.apply_vote(1, true, false);
        poll.apply_vote(2, true, true);
        poll.apply_vote(2, false, true);
        assert_eq!((poll.count(1).count, poll.count(1).me_voted), (2, false));
        assert_eq!((poll.count(2).count, poll.count(2).me_voted), (2, true));
        assert_eq!(poll.my_votes(), [2]);
    }

    #[test]
    fn a_repeated_own_vote_event_is_not_double_counted() {
        let mut poll = poll();
        poll.apply_vote(1, true, true);
        assert_eq!(poll.count(1).count, 3);
        poll.apply_vote(2, true, false);
        assert_eq!(poll.count(2).count, 0);
    }

    #[test]
    fn a_poll_closes_at_expiry_or_when_finalized() {
        let mut poll = poll();
        let before = chrono::DateTime::parse_from_rfc3339("2026-11-09T11:00:00Z").unwrap().with_timezone(&chrono::Utc);
        let after = chrono::DateTime::parse_from_rfc3339("2026-11-09T13:00:00Z").unwrap().with_timezone(&chrono::Utc);
        assert!(!poll.is_closed(before));
        assert!(poll.is_closed(after));
        poll.results.as_mut().unwrap().is_finalized = true;
        assert!(poll.is_closed(before));
    }

    #[test]
    fn the_create_payload_drops_blank_answers_and_trims() {
        let payload = poll_create_payload(" lunch? ", &["pizza ".into(), "  ".into(), "sushi".into()], 24, true);
        assert_eq!(payload["question"]["text"], "lunch?");
        assert_eq!(payload["answers"], serde_json::json!([{ "poll_media": { "text": "pizza" } }, { "poll_media": { "text": "sushi" } }]));
        assert_eq!((payload["duration"].as_u64(), payload["allow_multiselect"].as_bool()), (Some(24), Some(true)));
    }
}

#[cfg(test)]
mod thread_tests {
    use super::*;

    #[test]
    fn a_joined_thread_parses_with_its_metadata_and_membership() {
        let channel: Channel = serde_json::from_value(serde_json::json!({
            "id": "t1", "type": 11, "guild_id": "g", "parent_id": "c", "name": "Plans",
            "owner_id": "u", "message_count": 4, "member_count": 2,
            "thread_metadata": { "archived": false, "locked": false, "auto_archive_duration": 4320, "archive_timestamp": "2026-11-08T12:00:00+00:00" },
            "member": { "join_timestamp": "2026-11-08T12:00:00+00:00", "flags": 1 }
        }))
        .unwrap();
        assert!(channel.is_thread());
        assert!(channel.is_joined_thread());
        assert!(!channel.is_archived_thread());
        assert_eq!(channel.thread.message_count, Some(4));
        assert_eq!(channel.parent_id.as_deref(), Some("c"));
    }

    #[test]
    fn an_ordinary_channel_has_no_thread_fields() {
        let channel: Channel = serde_json::from_value(serde_json::json!({ "id": "c", "type": 0, "name": "general" })).unwrap();
        assert!(!channel.is_thread());
        assert!(channel.thread.thread_metadata.is_none());
        let json = serde_json::to_value(&channel).unwrap();
        assert!(json.get("thread_metadata").is_none());
    }

    #[test]
    fn a_message_that_started_a_thread_carries_it() {
        let message: Message = serde_json::from_value(serde_json::json!({
            "id": "m", "channel_id": "c", "content": "hi", "timestamp": "2026-11-08T12:00:00+00:00", "edited_timestamp": null,
            "author": { "id": "u", "username": "u", "discriminator": "0" },
            "thread": { "id": "t1", "type": 11, "parent_id": "c", "name": "Plans", "message_count": 3 }
        }))
        .unwrap();
        assert_eq!(message.thread.as_ref().map(|t| t.id.as_str()), Some("t1"));
    }
}

#[cfg(test)]
mod component_tests {
    use super::*;

    #[test]
    fn a_bot_message_parses_its_rows_buttons_and_selects() {
        let message: Message = serde_json::from_value(serde_json::json!({
            "id": "m", "channel_id": "c", "content": "", "timestamp": "2026-11-08T12:00:00+00:00", "edited_timestamp": null,
            "author": { "id": "b", "username": "bot", "discriminator": "0", "bot": true },
            "application_id": "app",
            "components": [
                { "type": 1, "components": [
                    { "type": 2, "style": 1, "label": "Yes", "custom_id": "yes" },
                    { "type": 2, "style": 5, "label": "Docs", "url": "https://example.com" },
                    { "type": 99, "weird": true }
                ]},
                { "type": 1, "components": [
                    { "type": 3, "custom_id": "pick", "placeholder": "Choose", "options": [ { "label": "A", "value": "a" }, { "label": "B", "value": "b", "default": true } ] }
                ]},
                "not even an object"
            ]
        }))
        .unwrap();
        assert_eq!(message.application_id.as_deref(), Some("app"));
        assert_eq!(message.components.len(), 2);
        let row = &message.components[0].components;
        assert_eq!(row.len(), 3);
        assert!(row[0].is_interactive() && !row[1].is_interactive());
        assert_eq!(message.components[1].components[0].options[1].default, true);
    }

    #[test]
    fn components_v2_nest_sections_and_containers() {
        let container: Component = serde_json::from_value(serde_json::json!({
            "type": 17, "accent_color": 16711680, "components": [
                { "type": 9, "components": [ { "type": 10, "content": "**Hello**" } ], "accessory": { "type": 2, "style": 2, "label": "Go", "custom_id": "go" } },
                { "type": 14, "divider": true, "spacing": 1 },
                { "type": 12, "items": [ { "media": { "url": "https://cdn/a.png" } } ] }
            ]
        }))
        .unwrap();
        assert_eq!(container.components[0].accessory.as_ref().unwrap().custom_id.as_deref(), Some("go"));
        assert_eq!(container.components[2].items[0].media.url, "https://cdn/a.png");
    }

    #[test]
    fn messages_without_components_serialize_without_them() {
        let message: Message = serde_json::from_value(serde_json::json!({
            "id": "m", "channel_id": "c", "content": "hi", "timestamp": "2026-11-08T12:00:00+00:00", "edited_timestamp": null,
            "author": { "id": "a", "username": "a", "discriminator": "0" }, "components": null
        }))
        .unwrap();
        let json = serde_json::to_value(&message).unwrap();
        assert!(json.get("components").is_none() && json.get("application_id").is_none());
    }
}

