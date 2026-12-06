use rustcord_client::models::{Channel, ChannelType, Emoji, Guild, Message, Presence, Relationship, RelationshipType, User};
use rustcord_client::sounds::Sound;
use std::collections::HashMap;

fn merge_read_state(
    local: &mut HashMap<String, String>,
    remote: &[rustcord_client::gateway::ChannelReadState],
) -> usize {
    let mut advanced = 0;
    for state in remote {
        let is_newer = local
            .get(&state.channel_id)
            .is_none_or(|seen| snowflake_value(&state.last_message_id) > snowflake_value(seen));
        if is_newer {
            local.insert(state.channel_id.clone(), state.last_message_id.clone());
            advanced += 1;
        }
    }
    advanced
}

const DISCORD_EPOCH_MS: i64 = 1_420_070_400_000;

fn snowflake_value(id: &str) -> u64 {
    id.parse().unwrap_or(0)
}

pub struct ChannelGroup<'a> {
    pub name: Option<&'a str>,
    pub channels: Vec<(&'a Channel, bool)>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum SettingsCategory {
    #[default]
    Account,
    Notifications,
    Activity,
    VoiceVideo,
    Keybinds,
    Appearance,
    Luna,
    About,
}

impl SettingsCategory {
    pub const ALL: [SettingsCategory; 8] = [
        SettingsCategory::Account,
        SettingsCategory::Notifications,
        SettingsCategory::Activity,
        SettingsCategory::VoiceVideo,
        SettingsCategory::Keybinds,
        SettingsCategory::Appearance,
        SettingsCategory::Luna,
        SettingsCategory::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsCategory::Account => "Account",
            SettingsCategory::Notifications => "Notifications",
            SettingsCategory::Activity => "Activity",
            SettingsCategory::VoiceVideo => "Voice & Video",
            SettingsCategory::Keybinds => "Keybinds",
            SettingsCategory::Appearance => "Appearance",
            SettingsCategory::Luna => "Luna Plugins",
            SettingsCategory::About => "About",
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct DmGroup {
    pub name: String,
    pub channels: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct GroupsFile {
    groups: Vec<DmGroup>,
}

fn config_dir() -> Option<std::path::PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::paths::config_dir()
}

fn groups_path() -> Option<std::path::PathBuf> {
    config_dir().map(|d| d.join("dm_groups.toml"))
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct GuildFolder {
    pub name: String,
    pub color: [f32; 4],
    pub guild_ids: Vec<String>,
    pub expanded: bool,
    #[serde(default)]
    pub discord_id: Option<u64>,
    #[serde(default)]
    pub discord_color: Option<u32>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum RailItem {
    Guild(String),
    Folder(usize),
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct RailFile {
    folders: Vec<GuildFolder>,
    order: Vec<RailItem>,
}

fn rail_path() -> Option<std::path::PathBuf> {
    config_dir().map(|d| d.join("server_rail.toml"))
}

fn notes_path() -> Option<std::path::PathBuf> {
    config_dir().map(|d| d.join("notes.toml"))
}

fn read_state_path() -> Option<std::path::PathBuf> {
    config_dir().map(|d| d.join("read_state.toml"))
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct ReadStateFile {
    last_read: HashMap<String, String>,
}

pub fn load_read_state() -> HashMap<String, String> {
    let text = read_state_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    toml::from_str::<ReadStateFile>(&text).map(|f| f.last_read).unwrap_or_default()
}

pub fn load_notes() -> HashMap<String, String> {
    let text = notes_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    toml::from_str(&text).unwrap_or_default()
}

pub fn save_notes(notes: &HashMap<String, String>) {
    let Some(path) = notes_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = toml::to_string(notes) {
        let _ = std::fs::write(path, text);
    }
}

pub fn load_groups() -> Vec<DmGroup> {
    let text = groups_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    toml::from_str::<GroupsFile>(&text).map(|f| f.groups).unwrap_or_default()
}

pub fn load_rail() -> (Vec<GuildFolder>, Vec<RailItem>) {
    let text = rail_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let file = toml::from_str::<RailFile>(&text).unwrap_or_default();
    (file.folders, file.order)
}

fn frequently_used_path() -> Option<std::path::PathBuf> {
    config_dir().map(|d| d.join("frequently_used.toml"))
}

const FREQUENT_KEEP: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Usage {
    pub count: u32,
    pub last_used: i64,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct FrequentlyUsed {
    #[serde(default)]
    pub emojis: HashMap<String, Usage>,
    #[serde(default)]
    pub stickers: HashMap<String, Usage>,
}

impl FrequentlyUsed {
    pub fn load() -> Self {
        let text = frequently_used_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = frequently_used_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = toml::to_string(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn record(counts: &mut HashMap<String, Usage>, key: &str, now: i64) {
        let usage = counts.entry(key.to_string()).or_default();
        usage.count = usage.count.saturating_add(1);
        usage.last_used = now;
        if counts.len() > FREQUENT_KEEP {
            let keep: std::collections::HashSet<String> = Self::ranked(counts).into_iter().take(FREQUENT_KEEP).map(str::to_string).collect();
            counts.retain(|k, _| keep.contains(k));
        }
    }

    pub fn ranked(counts: &HashMap<String, Usage>) -> Vec<&str> {
        let mut entries: Vec<(&String, &Usage)> = counts.iter().collect();
        entries.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(b.1.last_used.cmp(&a.1.last_used)).then(a.0.cmp(b.0)));
        entries.into_iter().map(|(k, _)| k.as_str()).collect()
    }
}

pub struct StickerSection<'a> {
    pub key: String,
    pub name: &'a str,
    pub stickers: Vec<&'a rustcord_client::models::Sticker>,
}

#[cfg(feature = "screenshare")]
pub fn camera_video_key(user_id: &str) -> String {
    format!("camera:{user_id}")
}

#[cfg(feature = "screenshare")]
pub fn screen_preview_video_key(user_id: &str) -> String {
    format!("screen_preview:{user_id}")
}

pub const FREQUENT_SECTION: &str = "frequent";
const FREQUENT_STICKERS_SHOWN: usize = 12;
const FREQUENT_EMOJIS_SHOWN: usize = 24;

pub enum FrequentEmoji<'a> {
    Unicode(&'static emojis::Emoji),
    Custom(&'a Emoji),
}

fn custom_emoji_id(glyph: &str) -> Option<&str> {
    let inner = glyph.strip_prefix('<')?.strip_suffix('>')?;
    inner.rsplit(':').next().filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

pub struct ChannelEditor {
    pub guild_id: String,
    pub channel_id: Option<String>,
    pub name: String,
    pub topic: String,
    pub voice: bool,
    pub parent_id: Option<String>,
    pub focus: bool,
}

impl ChannelEditor {
    pub fn create(guild_id: String, parent_id: Option<String>) -> Self {
        Self { guild_id, channel_id: None, name: String::new(), topic: String::new(), voice: false, parent_id, focus: true }
    }

    pub fn edit(guild_id: String, channel: &Channel) -> Self {
        Self {
            guild_id,
            channel_id: Some(channel.id.clone()),
            name: channel.name.clone().unwrap_or_default(),
            topic: channel.topic.clone().unwrap_or_default(),
            voice: matches!(channel.kind, rustcord_client::models::ChannelType::GuildVoice | rustcord_client::models::ChannelType::GuildStageVoice),
            parent_id: channel.parent_id.clone(),
            focus: true,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum ServerSettingsCategory {
    #[default]
    Profile,
    Roles,
    Emoji,
    Stickers,
    Members,
    Invites,
    Bans,
    AuditLog,
    Delete,
}

impl ServerSettingsCategory {
    pub const ALL: [ServerSettingsCategory; 9] = [
        ServerSettingsCategory::Profile,
        ServerSettingsCategory::Roles,
        ServerSettingsCategory::Emoji,
        ServerSettingsCategory::Stickers,
        ServerSettingsCategory::Members,
        ServerSettingsCategory::Invites,
        ServerSettingsCategory::Bans,
        ServerSettingsCategory::AuditLog,
        ServerSettingsCategory::Delete,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ServerSettingsCategory::Profile => "Server Profile",
            ServerSettingsCategory::Roles => "Roles",
            ServerSettingsCategory::Emoji => "Emoji",
            ServerSettingsCategory::Stickers => "Stickers",
            ServerSettingsCategory::Members => "Members",
            ServerSettingsCategory::Invites => "Invites",
            ServerSettingsCategory::Bans => "Bans",
            ServerSettingsCategory::AuditLog => "Audit Log",
            ServerSettingsCategory::Delete => "Delete Server",
        }
    }
}

#[derive(Default)]
pub struct ServerSettings {
    pub guild_id: String,
    pub category: ServerSettingsCategory,
    pub name: String,
    pub member_filter: String,
    pub delete_confirm: String,
    pub delete_mfa_ticket: Option<String>,
    pub mfa_code: String,
    pub invites: Option<Result<Vec<rustcord_client::models::Invite>, String>>,
    pub bans: Option<Result<Vec<rustcord_client::models::Ban>, String>>,
    pub role_draft: Option<RoleDraft>,
    pub role_member_filter: String,
    pub emoji_rename: Option<(String, String)>,
    pub sticker_form: Option<StickerForm>,
    pub audit_log: Option<Result<Vec<rustcord_client::models::AuditLogEntry>, String>>,
    pub audit_log_users: HashMap<String, User>,
    pub audit_log_complete: bool,
}

impl ServerSettings {
    pub fn new(guild_id: String, name: String, category: ServerSettingsCategory) -> Self {
        Self { guild_id, name, category, ..Default::default() }
    }
}

pub enum StickerTarget {
    Upload(std::path::PathBuf),
    Edit(String),
}

pub struct StickerForm {
    pub target: StickerTarget,
    pub details: rustcord_client::rest::StickerDetails,
}

pub struct MemberAction {
    pub guild_id: String,
    pub user_id: String,
    pub name: String,
    pub ban: bool,
    pub reason: String,
    pub delete_message_seconds: u32,
}

impl MemberAction {
    pub fn new(guild_id: String, user_id: String, name: String, ban: bool) -> Self {
        Self { guild_id, user_id, name, ban, reason: String::new(), delete_message_seconds: 0 }
    }
}

pub const BAN_DELETE_CHOICES: &[(&str, u32)] = &[
    ("Don't delete any", 0),
    ("Previous hour", 60 * 60),
    ("Previous 6 hours", 6 * 60 * 60),
    ("Previous 12 hours", 12 * 60 * 60),
    ("Previous 24 hours", 24 * 60 * 60),
    ("Previous 3 days", 3 * 24 * 60 * 60),
    ("Previous 7 days", 7 * 24 * 60 * 60),
];

#[derive(Clone, PartialEq)]
pub struct RoleDraft {
    pub role_id: String,
    pub name: String,
    pub color: u32,
    pub hoist: bool,
    pub mentionable: bool,
    pub permissions: u64,
}

impl From<&rustcord_client::models::Role> for RoleDraft {
    fn from(role: &rustcord_client::models::Role) -> Self {
        Self {
            role_id: role.id.clone(),
            name: role.name.clone(),
            color: role.color,
            hoist: role.hoist,
            mentionable: role.mentionable,
            permissions: role.permissions,
        }
    }
}

pub const MUTE_CHOICES: &[(&str, i64)] = &[
    ("For 15 minutes", 15 * 60),
    ("For 1 hour", 60 * 60),
    ("For 3 hours", 3 * 60 * 60),
    ("For 8 hours", 8 * 60 * 60),
    ("For 24 hours", 24 * 60 * 60),
    ("Until I turn it back on", -1),
];

pub fn mute_active(muted: bool, config: Option<&rustcord_client::models::MuteConfig>, now: chrono::DateTime<chrono::Utc>) -> bool {
    if !muted {
        return false;
    }
    match config.and_then(|c| c.end_time.as_deref()) {
        Some(end) => chrono::DateTime::parse_from_rfc3339(end).map_or(true, |end| end.with_timezone(&chrono::Utc) > now),
        None => true,
    }
}

pub fn mute_patch(muted: bool, window_secs: i64, now: chrono::DateTime<chrono::Utc>) -> serde_json::Value {
    let end_time = (muted && window_secs > 0).then(|| (now + chrono::Duration::seconds(window_secs)).to_rfc3339());
    rustcord_client::models::mute_fields(muted, end_time, window_secs)
}

pub const TIMEOUT_CHOICES: &[(&str, i64)] = &[
    ("60 seconds", 60),
    ("5 minutes", 5 * 60),
    ("10 minutes", 10 * 60),
    ("1 hour", 60 * 60),
    ("1 day", 24 * 60 * 60),
    ("1 week", 7 * 24 * 60 * 60),
];

pub fn active_timeout(until: Option<&str>, now: chrono::DateTime<chrono::Utc>) -> Option<chrono::DateTime<chrono::Utc>> {
    let until = chrono::DateTime::parse_from_rfc3339(until?).ok()?.with_timezone(&chrono::Utc);
    (until > now).then_some(until)
}

pub const GIF_SEARCH_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(350);

#[derive(Default)]
pub struct GifPicker {
    pub query: String,
    pub edited_at: Option<std::time::Instant>,
    pub requested: Option<String>,
    pub shown_query: Option<String>,
    pub results: Vec<rustcord_client::models::Gif>,
    pub error: Option<String>,
}

impl GifPicker {
    pub fn due_query(&self, now: std::time::Instant) -> Option<String> {
        let query = self.query.trim();
        if self.requested.as_deref() == Some(query) {
            return None;
        }
        if self.edited_at.is_some_and(|edited| now.duration_since(edited) < GIF_SEARCH_DEBOUNCE) {
            return None;
        }
        Some(query.to_string())
    }

    pub fn apply(&mut self, query: String, result: Result<Vec<rustcord_client::models::Gif>, String>) -> bool {
        if self.requested.as_deref() != Some(query.as_str()) {
            return false;
        }
        match result {
            Ok(gifs) => {
                self.results = gifs;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        self.shown_query = Some(query);
        true
    }

    pub fn loading(&self) -> bool {
        self.requested.is_some() && self.requested != self.shown_query
    }
}

pub struct SearchState {
    pub scope: crate::backend::SearchScope,
    pub query: String,
    pub filters: crate::backend::SearchFilters,
    pub offset: u32,
    pub total: u32,
    pub results: Vec<Message>,
    pub status: SearchStatus,
}

#[derive(PartialEq)]
pub enum SearchStatus {
    Loading,
    Ready,
    Indexing { retry_after: f64 },
    Failed(String),
}

impl SearchState {
    pub fn page(&self) -> u32 {
        self.offset / rustcord_client::rest::SEARCH_PAGE_SIZE
    }

    pub fn pages(&self) -> u32 {
        self.total.div_ceil(rustcord_client::rest::SEARCH_PAGE_SIZE)
    }

    pub fn has_next_page(&self) -> bool {
        self.page() + 1 < self.pages()
    }
}

#[derive(Default)]
pub struct AppState {
    pub current_user: Option<User>,
    pub guilds: Vec<Guild>,
    pub dm_channels: Vec<Channel>,
    pub relationships: Vec<Relationship>,
    pub dm_search: String,
    pub sidebar_tab: usize,
    pub pending_sidebar_tab: Option<usize>,
    pub scroll_to_message: Option<String>,
    pub history_scroll_anchor: Option<(String, String)>,
    pub viewing_jumped_history: bool,
    pub sidebar_width: f32,
    pub groups: Vec<DmGroup>,
    pub new_group_name: String,
    pub context_dm: Option<String>,
    pub context_vc_member: Option<String>,
    pub profiles: HashMap<String, rustcord_client::models::UserProfile>,
    pub profiles_requested: std::collections::HashSet<String>,
    pub known_users: HashMap<String, User>,
    pub notes: HashMap<String, String>,
    pub profile_tab: usize,
    pub rpc_apps: Vec<crate::presence::RpcAppInfo>,
    pub manual_activity: [String; 3],
    pub notifications_enabled: bool,
    pub window_focused: bool,
    pub editing: Option<(String, String)>,
    pub focus_compose: bool,
    pub my_status: rustcord_client::models::PresenceStatus,
    pub custom_status_input: String,
    pub presence_seeded: bool,
    pub raise_requested: bool,
    pub pending_link: Option<crate::links::Link>,
    pub open_join_server: bool,
    pub update_channel: crate::updates::Channel,
    pub update_check: Option<crate::updates::Check>,
    pub update_checking: bool,
    pub update_announced: Option<String>,
    pub link_handler: Option<(bool, Option<String>)>,
    pub link_handler_error: Option<String>,
    pub link_handler_queried: bool,
    pub own_local_activities: Vec<rustcord_client::models::Activity>,
    pub own_session_activities: Vec<rustcord_client::models::Activity>,
    pub guild_channels: HashMap<String, Vec<Channel>>,
    pub guild_roles: HashMap<String, Vec<rustcord_client::models::Role>>,
    pub my_guild_roles: HashMap<String, Vec<String>>,
    pub guild_members: HashMap<String, Vec<rustcord_client::models::GuildMember>>,
    pub guild_members_requested: std::collections::HashSet<String>,
    pub show_members_panel: bool,
    pub messages: HashMap<String, Vec<std::sync::Arc<Message>>>,
    pub message_rows: HashMap<String, std::sync::Arc<crate::message_rows::ChannelRows>>,
    pub selected_guild: Option<String>,
    pub selected_channel: Option<String>,
    pub last_guild_channel: HashMap<String, String>,
    pub last_dm_channel: Option<String>,
    pub compose_buf: String,
    pub email_input: String,
    pub password_input: String,
    pub mfa_code_input: String,
    pub mfa_ticket: Option<String>,
    pub login_error: Option<String>,
    pub login_status: Option<String>,
    pub logged_in: bool,
    pub theme: crate::theme::Theme,
    pub theme_name_input: String,
    pub theme_save_status: Option<String>,
    pub status_message: Option<String>,
    pub last_seen_message_count: HashMap<String, usize>,
    pub loading_older_messages: bool,
    pub mic_gain: f32,
    pub denoise: bool,
    pub echo_cancel: bool,
    pub user_volumes: HashMap<String, f32>,
    pub reached_start: std::collections::HashSet<String>,
    pub incoming_calls: Vec<String>,
    pub soundboard_sounds: Vec<rustcord_client::models::SoundboardSound>,
    pub ringing: bool,
    pub pending_attachments: HashMap<String, Vec<PendingAttachment>>,
    pub poll_views: HashMap<String, PollView>,
    pub poll_card_heights: HashMap<String, f32>,
    pub poll_draft: Option<PollDraft>,
    pub devtools_requested: bool,
    pub font_fetches: HashMap<crate::theme::FontSpec, Option<String>>,
    pub next_attachment_id: u64,
    pub attachment_previews_requested: std::collections::HashSet<u64>,
    pub revealed_spoilers: std::collections::HashSet<usize>,
    pub typing_users: HashMap<String, HashMap<String, std::time::Instant>>,
    pub last_typing_sent: Option<std::time::Instant>,
    pub show_settings: bool,
    pub settings_category: SettingsCategory,
    pub profile_popout: Option<User>,
    pub image_lightbox: Option<String>,
    pub reply_target: Option<Message>,
    pub presences: HashMap<String, Presence>,
    pub guild_emojis: HashMap<String, Vec<Emoji>>,
    pub guild_stickers: HashMap<String, Vec<rustcord_client::models::Sticker>>,
    pub guild_stickers_requested: std::collections::HashSet<String>,
    pub sticker_packs: Vec<rustcord_client::models::StickerPack>,
    pub sticker_packs_requested: bool,
    pub sticker_picker_filter: String,
    pub sticker_picker_section: Option<String>,
    pub frequently_used: FrequentlyUsed,
    pub gif_picker: GifPicker,
    pub switcher_open: bool,
    pub switcher_focus_input: bool,
    pub switcher_query: String,
    pub switcher_selected: usize,
    pub mention_counts: HashMap<String, u32>,
    pub search_open: bool,
    pub search_follows_selection: bool,
    pub search_focus_input: bool,
    pub search_input: String,
    pub search_author_input: String,
    pub search_author: Option<String>,
    pub search_has: usize,
    pub search: Option<SearchState>,
    pub emoji_picker_filter: String,
    pub emoji_picker_target: Option<(String, String)>,
    pub emoji_picker_category: usize,
    pub emoji_autocomplete_selected: usize,
    pub mention_autocomplete_selected: usize,
    pub gateway_connected: bool,
    pub restored_from_cache: bool,
    pub session_retry_at: Option<std::time::Instant>,
    pub voice_channel_states: HashMap<String, Vec<rustcord_client::models::VoiceState>>,
    pub active_streams: HashMap<String, String>,
    pub watching_stream: Option<String>,
    pub watching_since: Option<std::time::Instant>,
    pub unwatching_stream: Option<String>,
    pub server_call_minimized: bool,
    pub server_call_focus_stream: bool,
    pub stream_zoom: crate::zoom::Zoom,
    pub lightbox_zoom: crate::zoom::Zoom,
    pub voice_started: HashMap<String, u64>,
    pub voice_status: HashMap<String, String>,
    pub voice_speaking_users: std::collections::HashSet<String>,
    pub connected_voice_channel: Option<(Option<String>, String)>,
    pub pending_voice_channel: Option<(Option<String>, String)>,
    pub voice_connecting: bool,
    pub screen_sharing: bool,
    pub camera_on: bool,
    pub camera_device: Option<String>,
    pub cameras: Vec<(String, String)>,
    pub cameras_loaded: bool,
    pub share_system_audio: bool,
    pub screen_audio_sources: Vec<(u32, String, bool)>,
    pub screen_audio_sources_loaded: bool,
    pub screen_audio_sources_error: Option<String>,
    pub selected_screen_audio_pid: Option<u32>,
    pub selected_screen_app_pid: Option<u32>,
    pub screen_share_max_height: u32,
    pub screen_share_fps: u32,
    pub show_screen_share_setup: bool,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub voice_input_devices: Vec<String>,
    pub voice_output_devices: Vec<String>,
    pub voice_stats: rustcord_client::voice_gateway::VoiceStats,
    pub voice_history: std::collections::VecDeque<rustcord_client::voice_gateway::VoiceStats>,
    pub screen_share_stats: rustcord_client::voice_gateway::VoiceStats,
    pub screen_share_history: std::collections::VecDeque<rustcord_client::voice_gateway::VoiceStats>,
    pub show_voice_info: bool,
    pub voice_joined_at: Option<std::time::Instant>,
    pub selected_input_device: Option<String>,
    pub selected_output_device: Option<String>,
    pub show_voice_device_picker: bool,
    pub rail_folders: Vec<GuildFolder>,
    pub rail_order: Vec<RailItem>,
    pub renaming_folder: Option<usize>,
    pub folder_rename_buf: String,
    pub last_read_message_id: HashMap<String, String>,
    pub join_invite_input: String,
    pub create_server_input: String,
    pub show_hidden_channels: bool,
    pub channel_context: Option<String>,
    pub channel_editor: Option<ChannelEditor>,
    pub server_settings: Option<ServerSettings>,
    pub member_action: Option<MemberAction>,
    pub guild_settings: HashMap<String, rustcord_client::models::GuildSettings>,
    pub guild_context: Option<(String, Option<usize>)>,
    pub keybinds: crate::keybinds::Keybinds,
    pub rebinding_action: Option<crate::keybinds::Action>,
    pub mic_test_running: bool,
    pub clock_24h: Option<bool>,
    pub invites: HashMap<String, crate::invites::InviteEntry>,
    pub pending_invite_voice: Option<(String, String)>,
    pub relationship_busy: std::collections::HashSet<String>,
    pub leave_guild_confirm: Option<String>,
    pub friend_nickname_edit: Option<(String, String)>,
    pub show_message_requests: bool,
    pub context_friend: Option<User>,
    pub relationship_confirm: Option<(crate::backend::RelationshipAction, String, String)>,
    pub mutual_server_labels: HashMap<String, String>,
    pub muted_before_deafen: bool,
    pub drafts: HashMap<String, String>,
    pub draft_channel: Option<String>,
    pub compose_placeholder: String,
    pub uploads: Vec<PendingUpload>,
    pub next_upload_id: u64,
    pub pins: HashMap<String, PinsState>,
    pub show_profile_panel: bool,
    pub add_people_selected: std::collections::HashSet<String>,
    pub add_people_filter: String,
    pub voice_clips: HashMap<String, VoiceClip>,
    pub voice_player: Option<VoicePlayback>,
    pub voice_play_pending: Option<String>,
    pub voice_recording: Option<VoiceRecording>,
    pub voice_messages_sending: std::collections::HashSet<String>,
    pub forward_dialog: Option<ForwardDialog>,
    pub thread_form: Option<ThreadForm>,
    pub thread_browser: Option<ThreadBrowser>,
    pub pending_interactions: HashMap<String, PendingInteraction>,
    pub interaction_errors: HashMap<String, String>,
    pub modal_form: Option<ModalForm>,
    pub select_drafts: HashMap<(String, String), Vec<String>>,
    pub command_indexes: HashMap<rustcord_client::rest::CommandScope, CachedCommandIndex>,
    pub command_index_loading: std::collections::HashSet<rustcord_client::rest::CommandScope>,
    pub command_picker_selected: usize,
    pub command_picker_dismissed: bool,
    pub active_command: Option<ActiveCommand>,
    pub pending_commands: Vec<PendingCommand>,
    pub forum_view: Option<ForumView>,
    pub reply_no_ping: bool,
    pub manual_unread: std::collections::HashSet<String>,
    pub slowmode_until: HashMap<String, std::time::Instant>,
    pub qr_login: QrLogin,
    pub close_to_tray: bool,
    pub share_game: bool,
    pub sound_volume: f32,
    pub call_sounds: bool,
    pub stream_sounds: bool,
    pub message_sounds: bool,
    pub stream_viewers: HashMap<String, Vec<String>>,
    pub sounded_voice_channel: Option<String>,
    pub luna: crate::luna::LunaSnapshot,
    pub luna_client: Option<crate::luna::LunaClient>,
    pub luna_enabled: bool,
    pub luna_plugins: Vec<String>,
    pub luna_details: std::collections::HashSet<std::path::PathBuf>,
    pub tray_available: bool,
    pub rail_sync_pending: bool,
    pub member_lists: HashMap<String, rustcord_client::member_list::MemberList>,
}

pub enum VoiceClip {
    Loading,
    Ready(std::sync::Arc<Vec<i16>>),
    Failed(String),
}

pub struct VoicePlayback {
    pub url: String,
    pub player: rustcord_client::voice_message::ClipPlayer,
}

pub struct VoiceRecording {
    pub channel_id: String,
    pub reply_to: Option<String>,
    pub recorder: rustcord_client::voice_message::ClipRecorder,
    pub levels: std::collections::VecDeque<f32>,
    pub last_level: std::time::Instant,
}

impl VoiceRecording {
    pub fn sample_level(&mut self) {
        if self.last_level.elapsed() < RECORDING_LEVEL_INTERVAL {
            return;
        }
        self.last_level = std::time::Instant::now();
        if self.levels.len() >= RECORDING_LEVEL_HISTORY {
            self.levels.pop_front();
        }
        self.levels.push_back(self.recorder.level());
    }
}

const RECORDING_LEVEL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(80);
const RECORDING_LEVEL_HISTORY: usize = 160;

pub const UNREAD_DMS_ON_RAIL: usize = 5;

#[derive(Default)]
pub enum QrLogin {
    #[default]
    Idle,
    Waiting,
    Code { modules: Vec<bool>, width: usize },
    Scanned { name: String, avatar_url: Option<String> },
    Finishing,
    Ended(String),
}

impl QrLogin {
    pub fn code(url: &str) -> Self {
        match qrcode::QrCode::new(url.as_bytes()) {
            Ok(code) => {
                let width = code.width();
                let modules = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
                QrLogin::Code { modules, width }
            }
            Err(e) => QrLogin::Ended(format!("couldn't draw the code: {e}")),
        }
    }

    pub fn apply(&mut self, step: rustcord_client::remote_auth::Step) {
        use rustcord_client::remote_auth::Step;
        *self = match step {
            Step::Code(url) => Self::code(&url),
            Step::Scanned { name, avatar_url } => QrLogin::Scanned { name, avatar_url },
        };
    }

    pub fn finish(&mut self, outcome: rustcord_client::remote_auth::Outcome) -> Option<String> {
        use rustcord_client::remote_auth::Outcome;
        match outcome {
            Outcome::Token(token) => {
                *self = QrLogin::Finishing;
                Some(token)
            }
            Outcome::Expired => {
                *self = QrLogin::Ended("The code expired.".into());
                None
            }
            Outcome::Cancelled => {
                *self = QrLogin::Ended("The login was cancelled on your phone.".into());
                None
            }
            Outcome::Failed(reason) => {
                *self = QrLogin::Ended(reason);
                None
            }
        }
    }
}

pub const INTERACTION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

pub struct PendingInteraction {
    pub message_id: Option<String>,
    pub started: std::time::Instant,
}

pub struct ModalForm {
    pub modal: rustcord_client::interactions::Modal,
    pub answers: HashMap<String, rustcord_client::interactions::ModalAnswer>,
    pub error: Option<String>,
    pub sending: Option<String>,
}

impl ModalForm {
    pub fn new(modal: rustcord_client::interactions::Modal) -> Self {
        Self { modal, answers: HashMap::new(), error: None, sending: None }
    }
}

#[derive(Clone)]
pub struct CachedCommandIndex {
    pub index: rustcord_client::commands::CommandIndex,
    pub stale: bool,
}

pub struct ActiveCommand {
    pub channel_id: String,
    pub entry: rustcord_client::commands::CommandEntry,
    pub app_name: Option<String>,
    pub values: Vec<String>,
    pub error: Option<String>,
    pub focus_first: bool,
}

impl ActiveCommand {
    pub fn new(channel_id: String, entry: rustcord_client::commands::CommandEntry, app_name: Option<String>) -> Self {
        let values = vec![String::new(); entry.options.len()];
        Self { channel_id, entry, app_name, values, error: None, focus_first: true }
    }

    pub fn parsed(&self) -> Result<Vec<(rustcord_client::commands::CommandOption, serde_json::Value)>, String> {
        let mut out = Vec::new();
        for (option, text) in self.entry.options.iter().zip(&self.values) {
            if let Some(value) = rustcord_client::commands::parse_option(option, text)? {
                out.push((option.clone(), value));
            }
        }
        Ok(out)
    }
}

pub struct PendingCommand {
    pub nonce: String,
    pub channel_id: String,
    pub label: String,
    pub error: Option<String>,
}

pub const FORUM_CARDS_PER_FETCH: usize = 25;
pub const POST_DATA_BATCH: usize = 10;
pub const MAX_POST_TAGS: usize = 5;

pub struct ForumView {
    pub channel_id: String,
    pub archived: Vec<Channel>,
    pub loading_archived: bool,
    pub has_more: bool,
    pub first_messages: HashMap<String, Message>,
    pub requested: std::collections::HashSet<String>,
    pub search: String,
    pub new_post: Option<NewPost>,
}

impl ForumView {
    pub fn new(channel_id: String) -> Self {
        Self {
            channel_id,
            archived: Vec::new(),
            loading_archived: true,
            has_more: false,
            first_messages: HashMap::new(),
            requested: std::collections::HashSet::new(),
            search: String::new(),
            new_post: None,
        }
    }
}

#[derive(Default)]
pub struct NewPost {
    pub title: String,
    pub tags: Vec<String>,
    pub body: String,
    pub error: Option<String>,
}

impl NewPost {
    pub fn validate(&self, forum: &Channel) -> Result<(), &'static str> {
        if self.title.trim().is_empty() {
            return Err("Your post needs a title");
        }
        if self.body.trim().is_empty() {
            return Err("Your post needs a message");
        }
        if forum.forum.flags & rustcord_client::models::CHANNEL_FLAG_REQUIRE_TAG != 0 && self.tags.is_empty() {
            return Err("This forum requires a tag");
        }
        if self.tags.len() > MAX_POST_TAGS {
            return Err("A post can have at most 5 tags");
        }
        Ok(())
    }
}

pub struct ThreadBrowser {
    pub channel_id: String,
    pub archived: Vec<Channel>,
    pub loading: bool,
    pub has_more: bool,
    pub indexing: bool,
}

impl ThreadBrowser {
    pub fn new(channel_id: String) -> Self {
        Self { channel_id, archived: Vec::new(), loading: true, has_more: false, indexing: false }
    }
}

pub struct ThreadBrowserLists {
    pub joined: Vec<Channel>,
    pub active: Vec<Channel>,
    pub archived: Vec<Channel>,
}

pub struct ThreadForm {
    pub channel_id: String,
    pub parent_kind: ChannelType,
    pub auto_archive_minutes: u32,
    pub message_id: Option<String>,
    pub message_preview: Option<String>,
    pub default_name: String,
    pub name: String,
    pub private: bool,
    pub starter: String,
    pub error: Option<String>,
}

pub const THREAD_NAME_LIMIT: usize = 100;
const DEFAULT_THREAD_NAME_CHARS: usize = 40;
const DEFAULT_AUTO_ARCHIVE_MINUTES: u32 = 4320;

impl ThreadForm {
    pub fn new(parent: &Channel, message: Option<&Message>) -> Self {
        Self {
            channel_id: parent.id.clone(),
            parent_kind: parent.kind,
            auto_archive_minutes: parent.thread.default_auto_archive_duration.unwrap_or(DEFAULT_AUTO_ARCHIVE_MINUTES),
            message_id: message.map(|m| m.id.clone()),
            message_preview: message.map(|m| m.content.chars().take(200).collect()),
            default_name: message.map(default_thread_name).unwrap_or_default(),
            name: String::new(),
            private: false,
            starter: String::new(),
            error: None,
        }
    }

    pub fn allows_private(&self) -> bool {
        self.message_id.is_none() && self.parent_kind == ChannelType::GuildText
    }

    pub fn thread_kind(&self) -> ChannelType {
        match (self.parent_kind, self.private && self.allows_private()) {
            (ChannelType::GuildAnnouncement, _) => ChannelType::GuildAnnouncementThread,
            (_, true) => ChannelType::GuildPrivateThread,
            (_, false) => ChannelType::GuildPublicThread,
        }
    }

    pub fn validate(&self) -> Result<(String, Option<String>), &'static str> {
        let name = self.name.trim();
        let name = if name.is_empty() { self.default_name.as_str() } else { name };
        if name.is_empty() {
            return Err("Thread Name is required");
        }
        let starter = self.starter.trim();
        if self.message_id.is_none() && starter.is_empty() {
            return Err("Starter Message is required");
        }
        let name: String = name.chars().take(THREAD_NAME_LIMIT).collect();
        Ok((name, (!starter.is_empty()).then(|| starter.to_string())))
    }
}

pub fn default_thread_name(message: &Message) -> String {
    if let Some(title) = message.embeds.iter().find_map(|embed| embed.title.as_deref()).map(str::trim).filter(|t| !t.is_empty()) {
        return title.chars().take(THREAD_NAME_LIMIT).collect();
    }
    let first_line = message
        .content
        .lines()
        .map(|line| line.trim_start_matches(['#', '-', ' ', '\t']).trim_end())
        .find(|line| !line.is_empty());
    let Some(line) = first_line else { return "Thread".into() };
    if line.chars().count() <= DEFAULT_THREAD_NAME_CHARS {
        return line.to_string();
    }
    let mut name = String::new();
    for word in line.split_whitespace() {
        let extra = if name.is_empty() { 0 } else { 1 };
        if name.chars().count() + extra + word.chars().count() > DEFAULT_THREAD_NAME_CHARS {
            break;
        }
        if extra == 1 {
            name.push(' ');
        }
        name.push_str(word);
    }
    if name.is_empty() {
        name = line.chars().take(DEFAULT_THREAD_NAME_CHARS).collect();
    }
    name.push_str("...");
    name
}

pub struct ForwardDialog {
    pub source: rustcord_client::models::MessageReference,
    pub preview: String,
    pub query: String,
    pub selected: Vec<String>,
    pub note: String,
}

pub const MAX_FORWARD_TARGETS: usize = 5;
pub const MIN_VOICE_MESSAGE_SECS: f64 = 0.5;

impl ForwardDialog {
    pub fn for_message(message: &Message) -> Self {
        let preview = match message.forwarded() {
            Some(snapshot) => forward_preview(&snapshot.content, snapshot.attachments.len(), snapshot.is_voice_message()),
            None => forward_preview(&message.content, message.attachments.len(), message.is_voice_message()),
        };
        Self {
            source: rustcord_client::models::MessageReference {
                kind: rustcord_client::models::MESSAGE_REFERENCE_FORWARD,
                message_id: Some(message.id.clone()),
                channel_id: Some(message.channel_id.clone()),
                guild_id: message.guild_id.clone(),
            },
            preview,
            query: String::new(),
            selected: Vec::new(),
            note: String::new(),
        }
    }

    pub fn toggle(&mut self, channel_id: &str) {
        match self.selected.iter().position(|id| id == channel_id) {
            Some(index) => {
                self.selected.remove(index);
            }
            None if self.selected.len() < MAX_FORWARD_TARGETS => self.selected.push(channel_id.to_string()),
            None => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForwardTarget {
    pub channel_id: String,
    pub label: String,
    pub detail: Option<String>,
}

fn forward_preview(content: &str, attachments: usize, voice: bool) -> String {
    let text: String = content.chars().take(120).collect();
    let text = if content.chars().count() > 120 { format!("{text}...") } else { text };
    match (text.is_empty(), voice, attachments) {
        (_, true, _) => "Voice message".to_string(),
        (true, _, 0) => "Message".to_string(),
        (true, _, 1) => "1 attachment".to_string(),
        (true, _, n) => format!("{n} attachments"),
        (false, _, _) => text,
    }
}

pub enum PinsState {
    Loading,
    Ready(Vec<Message>),
    Failed,
}

pub const MAX_POLL_ANSWERS: usize = 10;

#[derive(Default, Clone)]
pub struct PollView {
    pub selected: Vec<u32>,
    pub show_results: bool,
}

impl PollView {
    pub fn toggle(&mut self, answer_id: u32, multiselect: bool) {
        match (self.selected.iter().position(|&id| id == answer_id), multiselect) {
            (Some(index), _) => {
                self.selected.remove(index);
            }
            (None, true) => self.selected.push(answer_id),
            (None, false) => self.selected = vec![answer_id],
        }
    }
}

pub struct PollDraft {
    pub channel_id: String,
    pub question: String,
    pub answers: Vec<String>,
    pub duration_index: usize,
    pub multiselect: bool,
}

impl PollDraft {
    pub fn new(channel_id: String) -> Self {
        Self { channel_id, question: String::new(), answers: vec![String::new(), String::new()], duration_index: 3, multiselect: false }
    }

    pub fn filled_answers(&self) -> usize {
        self.answers.iter().filter(|a| !a.trim().is_empty()).count()
    }

    pub fn can_post(&self) -> bool {
        !self.question.trim().is_empty() && self.filled_answers() >= 1
    }
}

pub const MAX_ATTACHMENTS: usize = 10;

#[derive(Clone)]
pub enum AttachmentSource {
    Path(std::path::PathBuf),
    Bytes { bytes: std::sync::Arc<Vec<u8>>, content_type: String },
}

#[derive(Clone)]
pub struct PendingAttachment {
    pub id: u64,
    pub filename: String,
    pub source: AttachmentSource,
}

impl PendingAttachment {
    pub fn is_image(&self) -> bool {
        match &self.source {
            AttachmentSource::Bytes { content_type, .. } => content_type.starts_with("image/"),
            AttachmentSource::Path(_) => {
                let ext = self.filename.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
                matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
            }
        }
    }

    pub fn preview_key(&self) -> String {
        format!("local-attachment:{}", self.id)
    }
}

pub struct PendingUpload {
    pub id: u64,
    pub filename: String,
    pub progress: std::sync::Arc<rustcord_client::rest::UploadProgress>,
}

const TYPING_EXPIRY: std::time::Duration = std::time::Duration::from_secs(10);

impl AppState {
    pub fn toggle_voice_clip(&mut self, url: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        if let Some(playback) = self.voice_player.as_ref().filter(|p| p.url == url) {
            if playback.player.finished() {
                playback.player.seek(0.0);
                playback.player.set_paused(false);
            } else {
                playback.player.set_paused(!playback.player.paused());
            }
            return;
        }
        match self.voice_clips.get(url) {
            Some(VoiceClip::Ready(samples)) => {
                let samples = samples.clone();
                self.start_voice_playback(url, samples, 0.0);
            }
            Some(VoiceClip::Loading) => self.voice_play_pending = Some(url.to_string()),
            None | Some(VoiceClip::Failed(_)) => {
                self.voice_clips.insert(url.to_string(), VoiceClip::Loading);
                self.voice_play_pending = Some(url.to_string());
                let _ = cmd_tx.send(crate::backend::UiCommand::LoadVoiceClip { url: url.to_string() });
            }
        }
    }

    pub fn seek_voice_clip(&mut self, url: &str, fraction: f32) {
        if let Some(playback) = self.voice_player.as_ref().filter(|p| p.url == url) {
            playback.player.seek(fraction);
            playback.player.set_paused(false);
        } else if let Some(VoiceClip::Ready(samples)) = self.voice_clips.get(url) {
            let samples = samples.clone();
            self.start_voice_playback(url, samples, fraction);
        }
    }

    fn start_voice_playback(&mut self, url: &str, samples: std::sync::Arc<Vec<i16>>, fraction: f32) {
        self.voice_player = None;
        let start_at = (fraction.clamp(0.0, 1.0) * samples.len() as f32) as usize;
        match rustcord_client::voice_message::ClipPlayer::start(samples, start_at, self.selected_output_device.as_deref()) {
            Ok(player) => self.voice_player = Some(VoicePlayback { url: url.to_string(), player }),
            Err(e) => self.status_message = Some(format!("Couldn't play the voice message: {e}")),
        }
    }

    pub fn on_voice_clip_loaded(&mut self, url: String, result: Result<std::sync::Arc<Vec<i16>>, String>) {
        match result {
            Ok(samples) => {
                if self.voice_play_pending.as_deref() == Some(url.as_str()) {
                    self.voice_play_pending = None;
                    self.start_voice_playback(&url, samples.clone(), 0.0);
                }
                self.voice_clips.insert(url, VoiceClip::Ready(samples));
            }
            Err(e) => {
                if self.voice_play_pending.as_deref() == Some(url.as_str()) {
                    self.voice_play_pending = None;
                }
                self.voice_clips.insert(url, VoiceClip::Failed(e));
            }
        }
    }

    pub fn voice_clip_progress(&self, url: &str) -> Option<(f32, bool)> {
        let playback = self.voice_player.as_ref().filter(|p| p.url == url)?;
        Some((playback.player.progress(), !playback.player.paused() && !playback.player.finished()))
    }

    pub fn start_voice_recording(&mut self, channel_id: String) {
        if self.voice_recording.is_some() {
            return;
        }
        match rustcord_client::voice_message::ClipRecorder::start(self.selected_input_device.as_deref()) {
            Ok(recorder) => {
                if let Some(playback) = &self.voice_player {
                    playback.player.set_paused(true);
                }
                let reply_to = self.reply_target.as_ref().map(|m| m.id.clone());
                self.voice_recording = Some(VoiceRecording {
                    channel_id,
                    reply_to,
                    recorder,
                    levels: std::collections::VecDeque::new(),
                    last_level: std::time::Instant::now(),
                });
            }
            Err(e) => self.status_message = Some(format!("Couldn't start recording: {e}")),
        }
    }

    pub fn finish_voice_recording(&mut self, send: bool, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let Some(recording) = self.voice_recording.take() else { return };
        let samples = recording.recorder.finish();
        if !send {
            return;
        }
        if rustcord_client::voice_message::duration_secs(&samples) < MIN_VOICE_MESSAGE_SECS {
            self.status_message = Some("Voice message too short".into());
            return;
        }
        if recording.reply_to.is_some() {
            self.reply_target = None;
        }
        self.voice_messages_sending.insert(recording.channel_id.clone());
        let _ = cmd_tx.send(crate::backend::UiCommand::SendVoiceMessage {
            channel_id: recording.channel_id,
            samples,
            reply_to: recording.reply_to,
        });
    }

    pub fn forward_targets(&self, query: &str) -> Vec<ForwardTarget> {
        let query = query.trim().to_lowercase();
        let matches = |text: &str| query.is_empty() || text.to_lowercase().contains(&query);
        let dms = self.dm_channels.iter().map(|dm| ForwardTarget { channel_id: dm.id.clone(), label: self.dm_title(dm), detail: None });
        let channels = self.guilds.iter().flat_map(|guild| {
            self.guild_channels
                .get(&guild.id)
                .into_iter()
                .flatten()
                .filter(|c| matches!(c.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement) && self.can_view_channel(&guild.id, c))
                .map(|c| ForwardTarget {
                    channel_id: c.id.clone(),
                    label: format!("#{}", c.name.as_deref().unwrap_or("unknown")),
                    detail: Some(guild.name.clone()),
                })
        });
        dms.chain(channels).filter(|t| matches(&t.label) || t.detail.as_deref().is_some_and(matches)).collect()
    }

    pub fn voice_audio_active(&self) -> bool {
        self.voice_recording.is_some()
            || self.voice_play_pending.is_some()
            || self.voice_player.as_ref().is_some_and(|p| !p.player.paused() && !p.player.finished())
    }

    pub fn presence_for(&self, user_id: &str) -> rustcord_client::models::PresenceStatus {
        if self.current_user.as_ref().is_some_and(|u| u.id == user_id) {
            return self.my_status;
        }
        self.presences
            .get(user_id)
            .map(|p| {
                use rustcord_client::models::PresenceStatus::*;
                if p.status != Offline {
                    return p.status;
                }
                [p.client_status.desktop, p.client_status.mobile, p.client_status.web]
                    .into_iter()
                    .flatten()
                    .find(|status| *status != Offline && *status != Invisible)
                    .unwrap_or(p.status)
            })
            .unwrap_or(rustcord_client::models::PresenceStatus::Offline)
    }

    pub fn available_emojis(&self) -> Vec<(&Guild, &Emoji)> {
        self.guilds
            .iter()
            .filter_map(|g| self.guild_emojis.get(&g.id).map(|emojis| (g, emojis)))
            .flat_map(|(g, emojis)| emojis.iter().map(move |e| (g, e)))
            .collect()
    }

    pub fn save_groups(&self) {
        let Some(path) = groups_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = GroupsFile { groups: self.groups.iter().map(|g| DmGroup { name: g.name.clone(), channels: g.channels.clone() }).collect() };
        if let Ok(text) = toml::to_string(&file) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn save_rail(&mut self) {
        self.persist_rail();
        self.rail_sync_pending = true;
    }

    pub fn persist_rail(&self) {
        let Some(path) = rail_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = RailFile { folders: self.rail_folders.clone(), order: self.rail_order.clone() };
        if let Ok(text) = toml::to_string(&file) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn reconcile_rail_order(&mut self) {
        let known_guild_ids: std::collections::HashSet<String> = self.guilds.iter().map(|g| g.id.clone()).collect();

        for folder in &mut self.rail_folders {
            folder.guild_ids.retain(|id| known_guild_ids.contains(id.as_str()));
        }
        self.compact_folders();

        self.rail_order.retain(|item| match item {
            RailItem::Guild(id) => known_guild_ids.contains(id.as_str()),
            RailItem::Folder(_) => true,
        });

        let mut seen_folders = std::collections::HashSet::new();
        let mut seen_guilds = std::collections::HashSet::new();
        self.rail_order.retain(|item| match item {
            RailItem::Folder(idx) => seen_folders.insert(*idx),
            RailItem::Guild(id) => seen_guilds.insert(id.clone()),
        });

        let placed_guild_ids: std::collections::HashSet<String> = self
            .rail_order
            .iter()
            .filter_map(|item| match item {
                RailItem::Guild(id) => Some(id.clone()),
                RailItem::Folder(_) => None,
            })
            .chain(self.rail_folders.iter().flat_map(|f| f.guild_ids.iter().cloned()))
            .collect();

        let unplaced: Vec<RailItem> = self.guilds.iter().filter(|g| !placed_guild_ids.contains(&g.id)).map(|g| RailItem::Guild(g.id.clone())).collect();
        self.rail_order.splice(0..0, unplaced);
        self.persist_rail();
    }

    pub fn folder_label(&self, folder: &GuildFolder) -> String {
        if !folder.name.trim().is_empty() {
            return folder.name.clone();
        }
        let names: Vec<&str> = folder.guild_ids.iter().filter_map(|id| self.guilds.iter().find(|g| &g.id == id)).map(|g| g.name.as_str()).take(3).collect();
        if names.is_empty() { "Folder".into() } else { names.join(", ") }
    }

    pub fn apply_discord_rail(&mut self, entries: Vec<rustcord_client::user_settings::RailEntry>) {
        use rustcord_client::user_settings::RailEntry;
        let expanded: HashMap<u64, bool> = self.rail_folders.iter().filter_map(|f| Some((f.discord_id?, f.expanded))).collect();
        self.rail_folders.clear();
        self.rail_order.clear();
        for entry in entries {
            match entry {
                RailEntry::Guild(id) => self.rail_order.push(RailItem::Guild(id)),
                RailEntry::Folder(folder) => {
                    let color = folder.color.map(|rgb| [((rgb >> 16) & 0xff) as f32 / 255.0, ((rgb >> 8) & 0xff) as f32 / 255.0, (rgb & 0xff) as f32 / 255.0, 1.0]);
                    self.rail_folders.push(GuildFolder {
                        name: folder.name.unwrap_or_default(),
                        color: color.unwrap_or(self.theme.accent),
                        guild_ids: folder.guild_ids,
                        expanded: expanded.get(&folder.id).copied().unwrap_or(false),
                        discord_id: Some(folder.id),
                        discord_color: folder.color,
                    });
                    self.rail_order.push(RailItem::Folder(self.rail_folders.len() - 1));
                }
            }
        }
        self.rail_sync_pending = false;
        if self.guilds.is_empty() {
            self.persist_rail();
        } else {
            self.reconcile_rail_order();
        }
    }

    pub fn rail_entries(&mut self) -> Vec<rustcord_client::user_settings::RailEntry> {
        use rustcord_client::user_settings::{new_folder_id, Folder, RailEntry};
        for folder in &mut self.rail_folders {
            if folder.discord_id.is_none() {
                folder.discord_id = Some(new_folder_id());
            }
        }
        self.rail_order
            .iter()
            .filter_map(|item| match item {
                RailItem::Guild(id) => Some(RailEntry::Guild(id.clone())),
                RailItem::Folder(index) => self.rail_folders.get(*index).map(|folder| {
                    RailEntry::Folder(Folder {
                        id: folder.discord_id.unwrap_or_default(),
                        name: Some(folder.name.trim().to_string()).filter(|name| !name.is_empty()),
                        color: folder.discord_color,
                        guild_ids: folder.guild_ids.clone(),
                    })
                }),
            })
            .collect()
    }

    pub fn guild_has_active_voice(&self, guild_id: &str) -> bool {
        self.voice_channel_states.get(guild_id).is_some_and(|states| !states.is_empty())
    }

    pub fn folder_has_active_voice(&self, folder: &GuildFolder) -> bool {
        folder.guild_ids.iter().any(|id| self.guild_has_active_voice(id))
    }

    fn remove_guild_from_rail(&mut self, guild_id: &str) {
        self.rail_order.retain(|item| !matches!(item, RailItem::Guild(id) if id == guild_id));
        for folder in &mut self.rail_folders {
            folder.guild_ids.retain(|id| id != guild_id);
        }
    }

    fn compact_folders(&mut self) {
        let mut new_index = vec![None; self.rail_folders.len()];
        let mut compacted = Vec::with_capacity(self.rail_folders.len());
        for (old_idx, folder) in std::mem::take(&mut self.rail_folders).into_iter().enumerate() {
            if folder.guild_ids.is_empty() {
                continue;
            }
            new_index[old_idx] = Some(compacted.len());
            compacted.push(folder);
        }
        self.rail_folders = compacted;

        self.rail_order.retain_mut(|item| {
            if let RailItem::Folder(idx) = item {
                match new_index.get(*idx).copied().flatten() {
                    Some(new_idx) => *idx = new_idx,
                    None => return false,
                }
            }
            true
        });
        if let Some(idx) = self.renaming_folder {
            self.renaming_folder = new_index.get(idx).copied().flatten();
        }
    }

    pub fn move_guild_to_rail_index(&mut self, guild_id: &str, target_index: usize) {
        let was_before_target = self
            .rail_order
            .iter()
            .take(target_index)
            .any(|item| matches!(item, RailItem::Guild(id) if id == guild_id));
        self.remove_guild_from_rail(guild_id);
        self.compact_folders();
        let target_index = if was_before_target { target_index.saturating_sub(1) } else { target_index };
        let target_index = target_index.min(self.rail_order.len());
        self.rail_order.insert(target_index, RailItem::Guild(guild_id.to_string()));
        self.save_rail();
    }

    pub fn move_folder_to_rail_index(&mut self, folder_idx: usize, target_index: usize) {
        let Some(current_pos) = self.rail_order.iter().position(|item| matches!(item, RailItem::Folder(idx) if *idx == folder_idx)) else { return };
        let was_before_target = current_pos < target_index;
        self.rail_order.remove(current_pos);
        let target_index = if was_before_target { target_index.saturating_sub(1) } else { target_index };
        let target_index = target_index.min(self.rail_order.len());
        self.rail_order.insert(target_index, RailItem::Folder(folder_idx));
        self.save_rail();
    }

    pub fn move_guild_into_folder(&mut self, guild_id: &str, folder_idx: usize) {
        self.remove_guild_from_rail(guild_id);
        self.compact_folders();
        if let Some(folder) = self.rail_folders.get_mut(folder_idx) {
            folder.guild_ids.push(guild_id.to_string());
        }
        self.save_rail();
    }

    pub fn create_folder_from_guilds(&mut self, dragged_guild_id: &str, target_guild_id: &str) {
        self.remove_guild_from_rail(dragged_guild_id);
        self.compact_folders();
        let Some(target_pos) = self.rail_order.iter().position(|item| matches!(item, RailItem::Guild(id) if id == target_guild_id)) else { return };

        let folder = GuildFolder {
            name: String::new(),
            color: self.theme.accent,
            guild_ids: vec![target_guild_id.to_string(), dragged_guild_id.to_string()],
            expanded: false,
            discord_id: Some(rustcord_client::user_settings::new_folder_id()),
            discord_color: None,
        };
        self.rail_folders.push(folder);
        let folder_idx = self.rail_folders.len() - 1;
        self.rail_order[target_pos] = RailItem::Folder(folder_idx);
        self.save_rail();
    }

    pub fn remove_guild_from_folder(&mut self, folder_idx: usize, guild_id: &str) {
        let Some(folder) = self.rail_folders.get_mut(folder_idx) else { return };
        folder.guild_ids.retain(|id| id != guild_id);
        self.compact_folders();
        self.rail_order.push(RailItem::Guild(guild_id.to_string()));
        self.save_rail();
    }

    pub fn refresh_own_presence(&mut self) {
        use rustcord_client::models::{ClientStatus, PartialUser, Presence};
        let Some(me) = self.current_user.as_ref().map(|user| user.id.clone()) else { return };
        let mut activities = self.own_local_activities.clone();
        for activity in &self.own_session_activities {
            if !activities.iter().any(|known| known.kind == activity.kind && known.name == activity.name) {
                activities.push(activity.clone());
            }
        }
        activities.sort_by_key(|activity| activity.kind != 4);
        let client_status = ClientStatus { desktop: Some(self.my_status), ..Default::default() };
        self.presences.insert(me.clone(), Presence { user: PartialUser { id: me }, status: self.my_status, client_status, activities });
    }

    pub fn apply_status_settings(&mut self, settings: Option<rustcord_client::user_settings::StatusSettings>, now_ms: u64) -> Option<(String, Option<String>)> {
        use rustcord_client::models::PresenceStatus;
        let settings = match settings {
            Some(settings) => settings,
            None if !self.presence_seeded => Default::default(),
            None => return None,
        };
        let key = settings.status.unwrap_or_else(|| "online".into());
        self.my_status = match key.as_str() {
            "idle" => PresenceStatus::Idle,
            "dnd" => PresenceStatus::Dnd,
            "invisible" => PresenceStatus::Invisible,
            _ => PresenceStatus::Online,
        };
        let custom = settings.custom_text.filter(|_| settings.custom_expires_at_ms.is_none_or(|expires| expires > now_ms));
        self.custom_status_input = custom.clone().unwrap_or_default();
        self.presence_seeded = true;
        self.refresh_own_presence();
        Some((key, custom))
    }

    pub fn activity_for(&self, user_id: &str) -> Option<String> {
        let acts = &self.presences.get(user_id)?.activities;
        acts.iter().find(|a| a.kind != 4).or_else(|| acts.first()).map(|a| a.summary_title()).filter(|s| !s.is_empty())
    }

    pub fn status_line_for(&self, user_id: &str) -> Option<(Option<rustcord_client::models::ActivityEmoji>, String)> {
        let activities = &self.presences.get(user_id)?.activities;
        if let Some(custom) = activities.iter().find(|a| a.kind == 4) {
            let text = custom.state.clone().unwrap_or_default();
            if !text.is_empty() || custom.emoji.is_some() {
                return Some((custom.emoji.clone(), text));
            }
        }
        activities.iter().find(|a| a.kind != 4).map(|a| (None, a.summary_title())).filter(|(_, s)| !s.is_empty())
    }

    pub fn platform_for(&self, user_id: &str) -> Option<&'static str> {
        let presence = self.presences.get(user_id)?;
        let cs = &presence.client_status;
        if cs.mobile.is_some() {
            Some("Mobile")
        } else if cs.desktop.is_some() {
            Some("Desktop")
        } else if cs.web.is_some() {
            Some("Web")
        } else {
            None
        }
    }

    pub fn note_typing(&mut self, channel_id: String, user_id: String) {
        self.typing_users
            .entry(channel_id)
            .or_default()
            .insert(user_id, std::time::Instant::now());
    }

    pub fn typing_users_for(&self, channel_id: &str) -> Vec<&str> {
        let Some(users) = self.typing_users.get(channel_id) else { return Vec::new() };
        let now = std::time::Instant::now();
        users
            .iter()
            .filter(|(_, started)| now.duration_since(**started) < TYPING_EXPIRY)
            .map(|(user_id, _)| user_id.as_str())
            .collect()
    }

    pub fn typing_display_name(&self, channel_id: &str, user_id: &str) -> String {
        if let Some(dm) = self.dm_channels.iter().find(|c| c.id == channel_id) {
            if let Some(user) = dm.recipients.iter().find(|u| u.id == user_id) {
                return user.global_name.clone().unwrap_or_else(|| user.username.clone());
            }
        }
        if let Some(messages) = self.messages.get(channel_id) {
            if let Some(msg) = messages.iter().rev().find(|m| m.author.id == user_id) {
                return msg.author.global_name.clone().unwrap_or_else(|| msg.author.username.clone());
            }
        }
        "Someone".to_string()
    }

    pub fn push_message(&mut self, message: Message) {
        self.known_users.insert(message.author.id.clone(), message.author.clone());
        if let Some(dm) = self.dm_channels.iter_mut().find(|c| c.id == message.channel_id) {
            dm.last_message_id = Some(message.id.clone());
        }
        if let Some(guild_id) = &message.guild_id {
            if let Some(channels) = self.guild_channels.get_mut(guild_id) {
                if let Some(channel) = channels.iter_mut().find(|c| c.id == message.channel_id) {
                    channel.last_message_id = Some(message.id.clone());
                    if channel.is_thread() {
                        channel.thread.message_count = Some(channel.thread.message_count.unwrap_or(0) + 1);
                    }
                }
            }
        }
        self.message_rows.remove(&message.channel_id);
        let list = self.messages.entry(message.channel_id.clone()).or_default();
        let new_id = snowflake_value(&message.id);
        let insert_at = list.partition_point(|m| snowflake_value(&m.id) <= new_id);
        list.insert(insert_at, std::sync::Arc::new(message));
    }

    pub fn save_read_state(&self) {
        let Some(path) = read_state_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = ReadStateFile { last_read: self.last_read_message_id.clone() };
        if let Ok(text) = toml::to_string(&file) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn mark_channel_read(&mut self, channel_id: &str, message_id: &str) -> bool {
        let is_newer = self
            .last_read_message_id
            .get(channel_id)
            .is_none_or(|seen| snowflake_value(message_id) > snowflake_value(seen));
        if is_newer {
            self.last_read_message_id.insert(channel_id.to_string(), message_id.to_string());
            self.mention_counts.remove(channel_id);
            self.save_read_state();
        }
        is_newer
    }

    pub fn mark_unread_from(&mut self, channel_id: &str, message_id: &str) -> String {
        let target = snowflake_value(message_id);
        let previous = self
            .messages
            .get(channel_id)
            .and_then(|list| list.iter().rev().map(|m| m.id.clone()).find(|id| snowflake_value(id) < target))
            .unwrap_or_else(|| target.saturating_sub(1).to_string());
        self.last_read_message_id.insert(channel_id.to_string(), previous.clone());
        self.manual_unread.insert(channel_id.to_string());
        self.message_rows.remove(channel_id);
        self.save_read_state();
        previous
    }

    pub fn composer_block(&self, channel_id: &str) -> Option<&'static str> {
        use rustcord_client::permissions::{MANAGE_THREADS, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS};
        if self.is_message_request(channel_id) {
            return Some("Accept this message request to reply.");
        }
        let channel = self.find_guild_channel(channel_id)?;
        let guild_id = channel.guild_id.clone()?;
        if self.current_user.is_none() || !self.guild_roles.contains_key(&guild_id) {
            return None;
        }
        if channel.is_thread() {
            let locked = channel.thread.thread_metadata.as_ref().is_some_and(|m| m.locked);
            if locked && !self.has_channel_permission(&guild_id, channel, MANAGE_THREADS) {
                return Some("This thread is locked.");
            }
            if !self.has_channel_permission(&guild_id, channel, SEND_MESSAGES_IN_THREADS) {
                return Some("You do not have permission to send messages in this thread.");
            }
            return None;
        }
        (!self.has_channel_permission(&guild_id, channel, SEND_MESSAGES)).then_some("You do not have permission to send messages in this channel.")
    }

    fn slowmode_exempt(&self, channel: &Channel) -> bool {
        use rustcord_client::permissions::{MANAGE_CHANNELS, MANAGE_MESSAGES};
        let Some(guild_id) = channel.guild_id.as_deref() else { return true };
        self.current_user.is_none()
            || self.has_channel_permission(guild_id, channel, MANAGE_MESSAGES)
            || self.has_channel_permission(guild_id, channel, MANAGE_CHANNELS)
    }

    pub fn note_message_sent(&mut self, channel_id: &str) {
        self.manual_unread.remove(channel_id);
        let Some(channel) = self.find_guild_channel(channel_id) else { return };
        let Some(seconds) = channel.rate_limit_per_user.filter(|&s| s > 0) else { return };
        if self.slowmode_exempt(channel) {
            return;
        }
        self.slowmode_until.insert(channel_id.to_string(), std::time::Instant::now() + std::time::Duration::from_secs(u64::from(seconds)));
    }

    pub fn slowmode_remaining(&self, channel_id: &str, now: std::time::Instant) -> Option<u64> {
        let until = self.slowmode_until.get(channel_id)?;
        let left = until.saturating_duration_since(now);
        (!left.is_zero()).then(|| left.as_secs() + u64::from(left.subsec_nanos() > 0))
    }

    pub fn slowmode_ticking(&self) -> bool {
        let now = std::time::Instant::now();
        self.selected_channel.as_deref().is_some_and(|c| self.slowmode_remaining(c, now).is_some())
    }

    pub fn unread_dms(&self) -> Vec<&Channel> {
        let now = chrono::Utc::now();
        let mut dms: Vec<&Channel> = self
            .dm_channels
            .iter()
            .filter(|dm| self.mention_count(&dm.id) > 0 && !self.is_channel_muted(None, &dm.id, now))
            .collect();
        dms.sort_by_key(|dm| std::cmp::Reverse(snowflake_value(dm.last_message_id.as_deref().unwrap_or(&dm.id))));
        dms.truncate(UNREAD_DMS_ON_RAIL);
        dms
    }

    pub fn someone_typing_in(&self, channel_id: &str) -> bool {
        self.typing_users_for(channel_id).iter().any(|id| self.current_user.as_ref().is_none_or(|me| me.id != *id))
    }

    pub fn dm_list_typing(&self) -> bool {
        self.selected_guild.is_none() && self.dm_channels.iter().any(|dm| self.someone_typing_in(&dm.id))
    }

    pub fn has_unread_attention(&self) -> bool {
        self.mention_counts.values().any(|&count| count > 0)
    }

    pub fn auto_read_allowed(&self, channel_id: &str) -> bool {
        !self.manual_unread.contains(channel_id)
    }

    pub fn apply_remote_read_state(&mut self, states: &[rustcord_client::gateway::ChannelReadState]) -> usize {
        for state in states {
            match state.mention_count {
                0 => {
                    self.mention_counts.remove(&state.channel_id);
                }
                count => {
                    self.mention_counts.insert(state.channel_id.clone(), count);
                }
            }
        }
        let advanced = merge_read_state(&mut self.last_read_message_id, states);
        if advanced > 0 {
            self.save_read_state();
        }
        advanced
    }

    pub fn upsert_channel(&mut self, mut channel: Channel) {
        match channel.guild_id.clone() {
            Some(guild_id) => {
                let channels = self.guild_channels.entry(guild_id).or_default();
                match channels.iter_mut().find(|c| c.id == channel.id) {
                    Some(existing) => {
                        if channel.is_thread() && channel.thread.member.is_none() {
                            channel.thread.member = existing.thread.member.take();
                        }
                        *existing = channel;
                    }
                    None => channels.push(channel),
                }
            }
            None => match self.dm_channels.iter_mut().find(|c| c.id == channel.id) {
                Some(existing) => *existing = channel,
                None => self.dm_channels.insert(0, channel),
            },
        }
    }

    pub fn remove_channel(&mut self, channel_id: &str, guild_id: Option<&str>) {
        match guild_id {
            Some(guild_id) => {
                if let Some(channels) = self.guild_channels.get_mut(guild_id) {
                    channels.retain(|c| c.id != channel_id);
                }
            }
            None => self.dm_channels.retain(|c| c.id != channel_id),
        }
        self.forget_channel(channel_id);
    }

    pub fn remove_guild(&mut self, guild_id: &str) {
        self.guilds.retain(|g| g.id != guild_id);
        if let Some(channels) = self.guild_channels.remove(guild_id) {
            for channel in channels {
                self.forget_channel(&channel.id);
            }
        }
        self.guild_roles.remove(guild_id);
        self.my_guild_roles.remove(guild_id);
        self.guild_emojis.remove(guild_id);
        self.guild_stickers.remove(guild_id);
        self.guild_members.remove(guild_id);
        if self.server_settings.as_ref().is_some_and(|s| s.guild_id == guild_id) {
            self.server_settings = None;
        }
        self.last_guild_channel.remove(guild_id);
        if self.selected_guild.as_deref() == Some(guild_id) {
            self.selected_guild = None;
            self.selected_channel = None;
        }
        self.reconcile_rail_order();
    }

    fn forget_channel(&mut self, channel_id: &str) {
        self.messages.remove(channel_id);
        self.message_rows.remove(channel_id);
        self.typing_users.remove(channel_id);
        self.last_read_message_id.remove(channel_id);
        self.last_guild_channel.retain(|_, remembered| remembered != channel_id);
        if self.last_dm_channel.as_deref() == Some(channel_id) {
            self.last_dm_channel = None;
        }
        if self.selected_channel.as_deref() == Some(channel_id) {
            self.selected_channel = None;
        }
    }

    pub fn update_guild(&mut self, guild_id: &str, name: Option<String>, icon: Option<String>) {
        if let Some(guild) = self.guilds.iter_mut().find(|g| g.id == guild_id) {
            if let Some(name) = name {
                guild.name = name;
            }
            guild.icon = icon;
        }
    }

    pub fn apply_reaction(
        &mut self,
        channel_id: &str,
        message_id: &str,
        user_id: &str,
        emoji: rustcord_client::models::ReactionEmoji,
        added: bool,
    ) {
        let is_me = self.current_user.as_ref().is_some_and(|u| u.id == user_id);
        self.message_rows.remove(channel_id);
        let Some(msg) = self.messages.get_mut(channel_id).and_then(|l| l.iter_mut().find(|m| m.id == message_id)) else {
            return;
        };
        apply_reaction_to(&mut std::sync::Arc::make_mut(msg).reactions, emoji, is_me, added);
    }

    pub fn clear_reactions(&mut self, channel_id: &str, message_id: &str) {
        self.message_rows.remove(channel_id);
        if let Some(msg) = self.messages.get_mut(channel_id).and_then(|l| l.iter_mut().find(|m| m.id == message_id)) {
            std::sync::Arc::make_mut(msg).reactions.clear();
        }
    }

    pub fn apply_passive_update(
        &mut self,
        guild_id: &str,
        channels: Vec<(String, String)>,
        voice_states: Vec<rustcord_client::models::VoiceState>,
        removed_voice_users: Vec<String>,
        members: Vec<rustcord_client::models::GuildMember>,
        complete: bool,
    ) {
        if let Some(guild_channels) = self.guild_channels.get_mut(guild_id) {
            for (channel_id, last_message_id) in channels {
                if let Some(channel) = guild_channels.iter_mut().find(|c| c.id == channel_id) {
                    if channel.last_message_id.as_deref().is_none_or(|old| snowflake_value(&last_message_id) > snowflake_value(old)) {
                        channel.last_message_id = Some(last_message_id);
                    }
                }
            }
        }
        if let Some(states) = self.voice_channel_states.get_mut(guild_id) {
            states.retain(|s| !removed_voice_users.contains(&s.user_id) && (!complete || voice_states.iter().any(|v| v.user_id == s.user_id)));
        }
        for voice_state in voice_states {
            self.apply_voice_state(voice_state);
        }
        for member in members {
            self.known_users.insert(member.user.id.clone(), member.user.clone());
            self.upsert_guild_member(guild_id, member);
        }
    }

    pub fn clear_reaction_emoji(&mut self, channel_id: &str, message_id: &str, emoji: &rustcord_client::models::ReactionEmoji) {
        self.message_rows.remove(channel_id);
        if let Some(msg) = self.messages.get_mut(channel_id).and_then(|l| l.iter_mut().find(|m| m.id == message_id)) {
            std::sync::Arc::make_mut(msg).reactions.retain(|r| r.emoji.key() != emoji.key());
        }
    }

    pub fn switcher_entries(&self) -> Vec<crate::switcher::Entry> {
        use crate::switcher::{Entry, Target};
        use rustcord_client::models::ChannelType;

        let mut entries = Vec::new();
        for dm in &self.dm_channels {
            let icon = dm
                .recipients
                .first()
                .map(|u| {
                    rustcord_client::cdn::avatar_url(u, 64)
                        .unwrap_or_else(|| rustcord_client::cdn::default_avatar_url(u))
                })
                .map(crate::switcher::Icon::Image)
                .unwrap_or(crate::switcher::Icon::Channel);
            entries.push(Entry {
                label: self.dm_title(dm),
                context: Some("Direct Message".to_string()),
                icon,
                target: Target::Dm { channel_id: dm.id.clone() },
            });
        }
        for guild in &self.guilds {
            let icon = match rustcord_client::cdn::guild_icon_url(guild, 64) {
                Some(url) => crate::switcher::Icon::Image(url),
                None => crate::switcher::Icon::Initials(crate::switcher::initials(&guild.name)),
            };
            entries.push(Entry {
                label: guild.name.clone(),
                context: Some("Server".to_string()),
                icon,
                target: Target::Guild { guild_id: guild.id.clone() },
            });
            let Some(channels) = self.guild_channels.get(&guild.id) else { continue };
            for channel in channels {
                if !matches!(channel.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement) {
                    continue;
                }
                if !self.can_view_channel(&guild.id, channel) {
                    continue;
                }
                let Some(name) = channel.name.as_ref() else { continue };
                entries.push(Entry {
                    label: format!("#{name}"),
                    context: Some(guild.name.clone()),
                    icon: crate::switcher::Icon::Channel,
                    target: Target::Channel { guild_id: guild.id.clone(), channel_id: channel.id.clone() },
                });
            }
        }
        entries
    }

    pub fn channel_name_map(&self) -> HashMap<String, String> {
        let guild = self.guild_channels.values().flatten();
        let dm = self.dm_channels.iter();
        guild
            .chain(dm)
            .filter_map(|c| c.name.as_ref().map(|n| (c.id.clone(), n.clone())))
            .collect()
    }

    pub fn role_name_map(&self) -> HashMap<String, (String, Option<[f32; 4]>)> {
        let Some(guild_id) = self.selected_guild.as_ref() else { return HashMap::new() };
        let Some(roles) = self.guild_roles.get(guild_id) else { return HashMap::new() };
        roles.iter().map(|r| (r.id.clone(), (r.name.clone(), r.rgba()))).collect()
    }

    pub fn color_for_roles(&self, guild_id: &str, member_role_ids: &[String]) -> Option<[f32; 4]> {
        let roles = self.guild_roles.get(guild_id)?;
        roles
            .iter()
            .filter(|r| member_role_ids.iter().any(|id| id == &r.id))
            .filter(|r| r.color != 0)
            .max_by_key(|r| r.position)
            .and_then(|r| r.rgba())
    }

    pub fn member_color(&self, guild_id: &str, user_id: &str) -> Option<[f32; 4]> {
        let member = self.guild_members.get(guild_id)?.iter().find(|m| m.user.id == user_id)?;
        self.color_for_roles(guild_id, &member.roles)
    }

    pub fn replace_guild_channels(&mut self, guild_id: String, mut channels: Vec<Channel>) {
        if let Some(previous) = self.guild_channels.remove(&guild_id) {
            let known: std::collections::HashSet<String> = channels.iter().map(|c| c.id.clone()).collect();
            channels.extend(previous.into_iter().filter(|c| c.is_thread() && !known.contains(&c.id)));
        }
        self.guild_channels.insert(guild_id, channels);
    }

    pub fn sync_threads(&mut self, guild_id: &str, parent_ids: Option<&[String]>, threads: Vec<Channel>) {
        let selected = self.selected_channel.clone();
        let channels = self.guild_channels.entry(guild_id.to_string()).or_default();
        channels.retain(|c| {
            let in_scope = c.is_thread() && parent_ids.is_none_or(|ids| c.parent_id.as_ref().is_some_and(|p| ids.contains(p)));
            !in_scope || selected.as_deref() == Some(c.id.as_str())
        });
        for thread in threads {
            match channels.iter_mut().find(|c| c.id == thread.id) {
                Some(existing) => *existing = thread,
                None => channels.push(thread),
            }
        }
    }

    fn thread_mut(&mut self, thread_id: &str) -> Option<&mut Channel> {
        self.guild_channels.values_mut().flatten().find(|c| c.id == thread_id && c.is_thread())
    }

    pub fn set_thread_membership(&mut self, thread_id: &str, member: Option<rustcord_client::models::ThreadMember>) {
        if let Some(thread) = self.thread_mut(thread_id) {
            thread.thread.member = member;
        }
    }

    pub fn apply_thread_members_update(&mut self, thread_id: &str, member_count: Option<u32>, added: &[String], removed: &[String]) {
        let me = self.current_user.as_ref().map(|u| u.id.clone());
        let Some(thread) = self.thread_mut(thread_id) else { return };
        if member_count.is_some() {
            thread.thread.member_count = member_count;
        }
        let Some(me) = me else { return };
        if removed.contains(&me) {
            thread.thread.member = None;
        } else if added.contains(&me) && thread.thread.member.is_none() {
            thread.thread.member = Some(Default::default());
        }
    }

    pub fn sidebar_threads(&self, guild_id: &str, parent_id: &str) -> Vec<&Channel> {
        let Some(channels) = self.guild_channels.get(guild_id) else { return Vec::new() };
        let mut threads: Vec<&Channel> = channels
            .iter()
            .filter(|c| c.is_thread() && c.parent_id.as_deref() == Some(parent_id))
            .filter(|c| {
                let selected = self.selected_channel.as_deref() == Some(c.id.as_str());
                selected || (c.is_joined_thread() && !c.is_archived_thread())
            })
            .collect();
        threads.sort_by(|a, b| {
            let newest = |c: &Channel| c.last_message_id.clone().unwrap_or_else(|| c.id.clone());
            snowflake_order(&newest(b), &newest(a))
        });
        threads
    }

    pub fn subscribe_member_list(&mut self, channel_id: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let Some(channel) = self.find_guild_channel(channel_id) else { return };
        if channel.is_forum() {
            return;
        }
        let Some(guild_id) = channel.guild_id.clone() else { return };
        let list_channel = match channel.parent_id.clone().filter(|_| channel.is_thread()) {
            Some(parent) => parent,
            None => channel.id.clone(),
        };
        if self.member_lists.get(&guild_id).is_some_and(|list| list.channel_id.as_deref() == Some(list_channel.as_str())) {
            return;
        }
        self.member_lists.insert(guild_id.clone(), rustcord_client::member_list::MemberList::for_channel(&list_channel));
        let _ = cmd_tx.send(crate::backend::UiCommand::SubscribeMemberList { guild_id, channel_id: list_channel });
    }

    pub fn resubscribe_member_list(&mut self, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        self.member_lists.clear();
        if let Some(channel_id) = self.selected_channel.clone() {
            self.subscribe_member_list(&channel_id, cmd_tx);
        }
    }

    pub fn apply_member_list_update(&mut self, update: rustcord_client::member_list::MemberListUpdate) {
        self.guild_members.entry(update.guild_id.clone()).or_default();
        for listed in update.members() {
            if let Some(member) = &listed.member {
                self.known_users.entry(member.user.id.clone()).or_insert_with(|| member.user.clone());
                self.upsert_guild_member(&update.guild_id, member.clone());
            }
            if let Some(presence) = &listed.presence {
                self.presences.insert(listed.user_id.clone(), presence.clone());
            }
        }
        if let Some(list) = self.member_lists.get_mut(&update.guild_id) {
            list.apply(&update);
        }
    }

    pub fn open_channel(&mut self, channel_id: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        self.manual_unread.clear();
        self.subscribe_member_list(channel_id, cmd_tx);
        let forum = self.find_guild_channel(channel_id).filter(|c| c.is_forum()).map(|c| c.guild_id.clone().unwrap_or_default());
        match forum {
            Some(guild_id) => {
                if self.forum_view.as_ref().is_none_or(|view| view.channel_id != channel_id) {
                    self.forum_view = Some(ForumView::new(channel_id.to_string()));
                    let _ = cmd_tx.send(crate::backend::UiCommand::LoadArchivedThreads { channel_id: channel_id.to_string(), guild_id, offset: 0 });
                }
            }
            None => {
                let _ = cmd_tx.send(crate::backend::UiCommand::SelectChannel { channel_id: channel_id.to_string() });
            }
        }
        self.selected_channel = Some(channel_id.to_string());
        self.server_call_minimized = true;
        self.remember_guild_channel(channel_id);
        let last_id = self.find_guild_channel(channel_id).and_then(|c| c.last_message_id.clone());
        if let Some(last_id) = last_id {
            if self.mark_channel_read(channel_id, &last_id) {
                let _ = cmd_tx.send(crate::backend::UiCommand::AckMessage { channel_id: channel_id.to_string(), message_id: last_id });
            }
        }
    }

    pub fn remember_guild_channel(&mut self, channel_id: &str) {
        if let Some(guild_id) = self.find_guild_channel(channel_id).and_then(|c| c.guild_id.clone()) {
            self.last_guild_channel.insert(guild_id, channel_id.to_string());
        }
    }

    pub fn open_dm(&mut self, channel_id: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let _ = cmd_tx.send(crate::backend::UiCommand::SelectChannel { channel_id: channel_id.to_string() });
        self.selected_guild = None;
        self.selected_channel = Some(channel_id.to_string());
        self.last_dm_channel = Some(channel_id.to_string());
        self.server_call_minimized = true;
    }

    pub fn open_dm_home(&mut self, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        match self.last_dm_channel.clone().filter(|id| self.dm_channels.iter().any(|dm| &dm.id == id)) {
            Some(channel_id) => self.open_dm(&channel_id, cmd_tx),
            None => {
                self.selected_guild = None;
                self.selected_channel = None;
            }
        }
    }

    pub fn select_guild(&mut self, guild_id: String, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let _ = cmd_tx.send(crate::backend::UiCommand::SelectGuild { guild_id: guild_id.clone() });
        let remembered = self.last_guild_channel.get(&guild_id).cloned().filter(|channel_id| {
            self.guild_channels.get(&guild_id).is_none_or(|channels| channels.iter().any(|c| &c.id == channel_id))
        });
        self.selected_guild = Some(guild_id);
        self.selected_channel = None;
        if let Some(channel_id) = remembered {
            self.open_channel(&channel_id, cmd_tx);
        }
    }

    pub fn forum_posts(&self, forum_id: &str) -> (Vec<Channel>, Vec<Channel>) {
        let Some(forum) = self.find_guild_channel(forum_id) else { return (Vec::new(), Vec::new()) };
        let by_creation = forum.forum.default_sort_order == Some(rustcord_client::models::FORUM_SORT_CREATION_DATE);
        let query = self.forum_view.as_ref().filter(|v| v.channel_id == forum_id).map(|v| v.search.trim().to_lowercase()).unwrap_or_default();
        let matches = |post: &Channel| query.is_empty() || post.name.as_deref().unwrap_or("").to_lowercase().contains(&query);
        let activity = |post: &Channel| {
            let id = if by_creation { post.id.clone() } else { post.last_message_id.clone().unwrap_or_else(|| post.id.clone()) };
            snowflake_value(&id)
        };
        let guild_id = forum.guild_id.clone().unwrap_or_default();
        let mut active: Vec<Channel> = self
            .guild_channels
            .get(&guild_id)
            .into_iter()
            .flatten()
            .filter(|c| c.is_thread() && c.parent_id.as_deref() == Some(forum_id) && !c.is_archived_thread() && matches(c))
            .cloned()
            .collect();
        active.sort_by(|a, b| b.is_pinned_post().cmp(&a.is_pinned_post()).then_with(|| activity(b).cmp(&activity(a))));
        let listed: std::collections::HashSet<String> = active.iter().map(|c| c.id.clone()).collect();
        let mut archived: Vec<Channel> = self
            .forum_view
            .as_ref()
            .filter(|v| v.channel_id == forum_id)
            .map(|v| v.archived.iter().filter(|c| !listed.contains(&c.id) && matches(c)).cloned().collect())
            .unwrap_or_default();
        archived.sort_by_key(|c| std::cmp::Reverse(snowflake_value(c.last_message_id.as_deref().unwrap_or(&c.id))));
        (active, archived)
    }

    pub fn forum_posts_missing_first_message(&self, forum_id: &str) -> Vec<String> {
        let Some(view) = self.forum_view.as_ref().filter(|v| v.channel_id == forum_id) else { return Vec::new() };
        let (active, _) = self.forum_posts(forum_id);
        active
            .iter()
            .take(FORUM_CARDS_PER_FETCH)
            .map(|post| post.id.clone())
            .filter(|id| !view.first_messages.contains_key(id) && !view.requested.contains(id))
            .collect()
    }

    pub fn request_forum_post_data(&mut self, forum_id: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let missing = self.forum_posts_missing_first_message(forum_id);
        let Some(view) = self.forum_view.as_mut() else { return };
        for batch in missing.chunks(POST_DATA_BATCH) {
            view.requested.extend(batch.iter().cloned());
            let _ = cmd_tx.send(crate::backend::UiCommand::LoadForumPostData { forum_id: forum_id.to_string(), thread_ids: batch.to_vec() });
        }
    }

    pub fn apply_forum_post_data(&mut self, forum_id: &str, posts: Vec<(String, Message)>) {
        let Some(view) = self.forum_view.as_mut().filter(|v| v.channel_id == forum_id) else { return };
        for (post_id, message) in posts {
            view.first_messages.insert(post_id, message);
        }
    }

    fn apply_forum_page(&mut self, channel_id: &str, offset: u32, page: &rustcord_client::rest::ThreadSearchPage) {
        let Some(view) = self.forum_view.as_mut().filter(|v| v.channel_id == channel_id) else { return };
        view.loading_archived = false;
        view.has_more = page.has_more;
        if offset == 0 {
            view.archived.clear();
        }
        for thread in &page.threads {
            if !view.archived.iter().any(|t| t.id == thread.id) {
                view.archived.push(thread.clone());
            }
        }
        for message in &page.first_messages {
            view.first_messages.insert(message.channel_id.clone(), message.clone());
        }
    }

    pub fn apply_archived_threads(&mut self, channel_id: &str, offset: u32, page: rustcord_client::rest::ThreadSearchPage) {
        self.apply_forum_page(channel_id, offset, &page);
        let Some(browser) = self.thread_browser.as_mut().filter(|b| b.channel_id == channel_id) else { return };
        browser.loading = false;
        browser.indexing = page.indexing;
        browser.has_more = page.has_more;
        if offset == 0 {
            browser.archived.clear();
        }
        for thread in page.threads {
            if !browser.archived.iter().any(|t| t.id == thread.id) {
                browser.archived.push(thread);
            }
        }
    }

    pub fn thread_browser_lists(&self, guild_id: &str, parent_id: &str) -> ThreadBrowserLists {
        let newest_first = |threads: &mut Vec<Channel>| {
            threads.sort_by(|a, b| {
                let newest = |c: &Channel| c.last_message_id.clone().unwrap_or_else(|| c.id.clone());
                snowflake_order(&newest(b), &newest(a))
            })
        };
        let known: Vec<&Channel> = self
            .guild_channels
            .get(guild_id)
            .into_iter()
            .flatten()
            .filter(|c| c.is_thread() && c.parent_id.as_deref() == Some(parent_id))
            .filter(|c| c.kind != ChannelType::GuildPrivateThread || c.is_joined_thread() || self.can_manage_threads(guild_id, c))
            .collect();
        let mut joined: Vec<Channel> = known.iter().filter(|c| c.is_joined_thread() && !c.is_archived_thread()).map(|c| (*c).clone()).collect();
        let mut active: Vec<Channel> = known.iter().filter(|c| !c.is_joined_thread() && !c.is_archived_thread()).map(|c| (*c).clone()).collect();
        let listed: std::collections::HashSet<&str> = joined.iter().chain(active.iter()).map(|c| c.id.as_str()).collect();
        let mut archived: Vec<Channel> = self
            .thread_browser
            .as_ref()
            .filter(|b| b.channel_id == parent_id)
            .map(|b| b.archived.iter().filter(|t| !listed.contains(t.id.as_str())).cloned().collect())
            .unwrap_or_default();
        newest_first(&mut joined);
        newest_first(&mut active);
        newest_first(&mut archived);
        ThreadBrowserLists { joined, active, archived }
    }

    pub fn can_manage_threads(&self, guild_id: &str, channel: &Channel) -> bool {
        self.current_user.is_some() && self.has_channel_permission(guild_id, channel, rustcord_client::permissions::MANAGE_THREADS)
    }

    pub fn can_close_thread(&self, guild_id: &str, thread: &Channel) -> bool {
        let owns = self.current_user.as_ref().is_some_and(|me| thread.thread.owner_id.as_deref() == Some(me.id.as_str()));
        owns || self.can_manage_threads(guild_id, thread)
    }

    pub fn start_interaction(&mut self, nonce: String, message_id: Option<String>, body: serde_json::Value, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        if let Some(message_id) = &message_id {
            self.interaction_errors.remove(message_id);
        }
        self.pending_interactions.insert(nonce.clone(), PendingInteraction { message_id, started: std::time::Instant::now() });
        let _ = cmd_tx.send(crate::backend::UiCommand::SendInteraction { nonce, body });
    }

    pub fn message_awaits_interaction(&self, message_id: &str) -> bool {
        self.pending_interactions.values().any(|p| p.message_id.as_deref() == Some(message_id))
    }

    pub fn command_scopes_for(&self, channel_id: &str) -> Vec<rustcord_client::rest::CommandScope> {
        use rustcord_client::rest::CommandScope;
        if let Some(guild_id) = self.find_guild_channel(channel_id).and_then(|c| c.guild_id.clone()) {
            return vec![CommandScope::Guild(guild_id), CommandScope::User];
        }
        let bot_dm = self
            .dm_channels
            .iter()
            .find(|c| c.id == channel_id)
            .is_some_and(|c| c.recipients.len() == 1 && c.recipients[0].bot);
        if bot_dm {
            vec![CommandScope::Channel(channel_id.to_string()), CommandScope::User]
        } else {
            vec![CommandScope::User]
        }
    }

    pub fn request_command_indexes(&mut self, channel_id: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        for scope in self.command_scopes_for(channel_id) {
            let wanted = self.command_indexes.get(&scope).is_none_or(|cached| cached.stale);
            if wanted && self.command_index_loading.insert(scope.clone()) {
                let _ = cmd_tx.send(crate::backend::UiCommand::LoadCommandIndex { scope });
            }
        }
    }

    pub fn apply_command_index(&mut self, scope: rustcord_client::rest::CommandScope, index: Option<rustcord_client::commands::CommandIndex>) {
        self.command_index_loading.remove(&scope);
        match index {
            Some(index) => {
                self.command_indexes.insert(scope, CachedCommandIndex { index, stale: false });
            }
            None => {
                if let Some(cached) = self.command_indexes.get_mut(&scope) {
                    cached.stale = false;
                }
            }
        }
    }

    pub fn mark_command_indexes_stale(&mut self, guild_id: Option<&str>) {
        use rustcord_client::rest::CommandScope;
        for (scope, cached) in self.command_indexes.iter_mut() {
            let affected = match (guild_id, scope) {
                (None, _) => true,
                (Some(id), CommandScope::Guild(guild)) => guild == id,
                (Some(_), CommandScope::Channel(_)) => true,
                (Some(_), CommandScope::User) => false,
            };
            if affected {
                cached.stale = true;
            }
        }
    }

    pub fn commands_for_channel(&self, channel_id: &str) -> (rustcord_client::commands::CommandIndex, bool) {
        let mut merged = rustcord_client::commands::CommandIndex::default();
        let mut loading = false;
        for scope in self.command_scopes_for(channel_id) {
            match self.command_indexes.get(&scope) {
                Some(cached) => merged = merged.merged(&cached.index),
                None => loading |= self.command_index_loading.contains(&scope),
            }
        }
        (merged, loading)
    }

    pub fn submit_active_command(&mut self, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let Some(active) = self.active_command.as_mut() else { return };
        let values = match active.parsed() {
            Ok(values) => values,
            Err(reason) => {
                active.error = Some(reason);
                return;
            }
        };
        let active = self.active_command.take().expect("active command");
        let guild_id = self.find_guild_channel(&active.channel_id).and_then(|c| c.guild_id.clone());
        let nonce = rustcord_client::interactions::nonce();
        let body = rustcord_client::commands::invoke(&active.entry, &values, guild_id.as_deref(), &active.channel_id, &nonce);
        self.pending_commands.push(PendingCommand { nonce: nonce.clone(), channel_id: active.channel_id.clone(), label: active.entry.label(), error: None });
        self.start_interaction(nonce, None, body, cmd_tx);
    }

    pub fn finish_interaction(&mut self, nonce: &str, failure: Option<String>) {
        if let Some(index) = self.pending_commands.iter().position(|p| p.nonce == nonce) {
            match &failure {
                Some(reason) => self.pending_commands[index].error = Some(reason.clone()),
                None => {
                    self.pending_commands.remove(index);
                }
            }
        }
        if let Some(form) = self.modal_form.as_mut().filter(|f| f.sending.as_deref() == Some(nonce)) {
            match &failure {
                Some(reason) => {
                    form.sending = None;
                    form.error = Some(reason.clone());
                }
                None => self.modal_form = None,
            }
        }
        let Some(pending) = self.pending_interactions.remove(nonce) else { return };
        if let (Some(message_id), Some(reason)) = (pending.message_id, failure) {
            self.interaction_errors.insert(message_id, reason);
        }
    }

    pub fn open_modal(&mut self, modal: rustcord_client::interactions::Modal) {
        if let Some(nonce) = &modal.nonce {
            self.pending_interactions.remove(nonce);
        }
        self.modal_form = Some(ModalForm::new(modal));
    }

    pub fn expire_interactions(&mut self, now: std::time::Instant) {
        let expired: Vec<String> = self
            .pending_interactions
            .iter()
            .filter(|(_, p)| now.duration_since(p.started) >= INTERACTION_TIMEOUT)
            .map(|(nonce, _)| nonce.clone())
            .collect();
        for nonce in expired {
            self.finish_interaction(&nonce, Some("The application did not respond".into()));
        }
    }

    pub fn find_guild_channel(&self, channel_id: &str) -> Option<&Channel> {
        self.guild_channels.values().flatten().find(|c| c.id == channel_id)
    }

    pub fn seed_guild_channels(&mut self, guilds: Vec<(String, Vec<Channel>)>) -> usize {
        let mut seeded = 0;
        for (guild_id, channels) in guilds {
            if self.guild_channels.contains_key(&guild_id) {
                continue;
            }
            self.guild_channels.insert(guild_id, channels);
            seeded += 1;
        }
        seeded
    }

    pub fn mention_count(&self, channel_id: &str) -> u32 {
        self.mention_counts.get(channel_id).copied().unwrap_or(0)
    }

    pub fn guild_mention_count(&self, guild_id: &str) -> u32 {
        let Some(channels) = self.guild_channels.get(guild_id) else { return 0 };
        channels.iter().map(|c| self.mention_count(&c.id)).sum()
    }

    pub fn channel_is_unread(&self, channel_id: &str, last_message_id: Option<&str>) -> bool {
        let Some(last_message_id) = last_message_id else { return false };
        let seen = match self.last_read_message_id.get(channel_id) {
            Some(seen) => snowflake_value(seen),
            None => match self.thread_join_snowflake(channel_id) {
                Some(joined) => joined,
                None => return true,
            },
        };
        snowflake_value(last_message_id) > seen
    }

    fn thread_join_snowflake(&self, channel_id: &str) -> Option<u64> {
        let joined = self.find_guild_channel(channel_id)?.thread.member.as_ref()?.join_timestamp.as_deref()?;
        let millis = chrono::DateTime::parse_from_rfc3339(joined).ok()?.timestamp_millis();
        Some((millis.checked_sub(DISCORD_EPOCH_MS)?.max(0) as u64) << 22)
    }

    pub fn guild_has_unread(&self, guild_id: &str) -> bool {
        let now = chrono::Utc::now();
        if self.is_guild_muted(guild_id, now) {
            return false;
        }
        let Some(channels) = self.guild_channels.get(guild_id) else { return false };
        channels
            .iter()
            .filter(|c| {
                matches!(c.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement)
                    || (c.is_joined_thread() && !c.is_archived_thread() && !c.thread.member.as_ref().is_some_and(|m| m.muted))
            })
            .any(|c| !self.is_channel_muted(Some(guild_id), &c.id, now) && self.channel_is_unread(&c.id, c.last_message_id.as_deref()))
    }

    pub fn channel_shows_unread(&self, guild_id: Option<&str>, channel_id: &str, last_message_id: Option<&str>) -> bool {
        !self.is_channel_muted(guild_id, channel_id, chrono::Utc::now()) && self.channel_is_unread(channel_id, last_message_id)
    }

    pub fn is_guild_muted(&self, guild_id: &str, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.guild_settings.get(guild_id).is_some_and(|s| mute_active(s.muted, s.mute_config.as_ref(), now))
    }

    fn channel_parent(&self, guild_id: &str, channel_id: &str) -> Option<&str> {
        self.guild_channels.get(guild_id)?.iter().find(|c| c.id == channel_id)?.parent_id.as_deref()
    }

    fn channel_and_parent_overrides(&self, guild_id: Option<&str>, channel_id: &str) -> Vec<&rustcord_client::models::ChannelOverride> {
        let Some(settings) = self.guild_settings.get(guild_id.unwrap_or("@me")) else { return Vec::new() };
        let parent = guild_id.and_then(|g| self.channel_parent(g, channel_id));
        [Some(channel_id), parent].into_iter().flatten().filter_map(|id| settings.channel_override(id)).collect()
    }

    pub fn is_channel_muted(&self, guild_id: Option<&str>, channel_id: &str, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.channel_and_parent_overrides(guild_id, channel_id)
            .iter()
            .any(|o| mute_active(o.muted, o.mute_config.as_ref(), now))
    }

    pub fn channel_mute_is_direct(&self, guild_id: Option<&str>, channel_id: &str, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.guild_settings
            .get(guild_id.unwrap_or("@me"))
            .and_then(|s| s.channel_override(channel_id))
            .is_some_and(|o| mute_active(o.muted, o.mute_config.as_ref(), now))
    }

    pub fn guild_notification_level(&self, guild_id: &str) -> u8 {
        use rustcord_client::models::{NOTIFY_INHERIT, NOTIFY_MENTIONS};
        match self.guild_settings.get(guild_id).map(|s| s.message_notifications) {
            Some(level) if level != NOTIFY_INHERIT => level,
            _ => NOTIFY_MENTIONS,
        }
    }

    pub fn channel_notification_override(&self, guild_id: &str, channel_id: &str) -> u8 {
        self.guild_settings
            .get(guild_id)
            .and_then(|s| s.channel_override(channel_id))
            .map_or(rustcord_client::models::NOTIFY_INHERIT, |o| o.message_notifications)
    }

    pub fn notification_level(&self, guild_id: &str, channel_id: &str) -> u8 {
        self.channel_and_parent_overrides(Some(guild_id), channel_id)
            .iter()
            .map(|o| o.message_notifications)
            .find(|level| *level != rustcord_client::models::NOTIFY_INHERIT)
            .unwrap_or_else(|| self.guild_notification_level(guild_id))
    }

    pub fn record_incoming_mention(&mut self, message: &Message, viewing: bool) {
        let Some(me) = self.current_user.as_ref().map(|u| u.id.clone()) else { return };
        if viewing || message.author.id == me {
            return;
        }
        let counts = match message.guild_id.as_deref() {
            None => !self.is_channel_muted(None, &message.channel_id, chrono::Utc::now()),
            Some(_) => message.mentions.iter().any(|u| u.id == me),
        };
        if counts {
            *self.mention_counts.entry(message.channel_id.clone()).or_default() += 1;
        }
    }

    pub fn mentions_me(&self, message: &Message) -> bool {
        self.current_user.as_ref().is_some_and(|me| message.mentions.iter().any(|u| u.id == me.id))
    }

    pub fn should_notify(&self, message: &Message, now: chrono::DateTime<chrono::Utc>) -> bool {
        use rustcord_client::models::{NOTIFY_ALL, NOTIFY_MENTIONS};
        let Some(me) = &self.current_user else { return false };
        if message.author.id == me.id {
            return false;
        }
        let guild_id = message.guild_id.as_deref();
        if self.is_channel_muted(guild_id, &message.channel_id, now) || self.is_message_request(&message.channel_id) {
            return false;
        }
        let Some(guild_id) = guild_id else { return true };
        if self.is_guild_muted(guild_id, now) {
            return false;
        }
        match self.notification_level(guild_id, &message.channel_id) {
            NOTIFY_ALL => true,
            NOTIFY_MENTIONS => message.mentions.iter().any(|u| u.id == me.id),
            _ => false,
        }
    }

    pub fn apply_guild_settings(&mut self, settings: Vec<rustcord_client::models::GuildSettings>) {
        for entry in settings {
            self.guild_settings.insert(entry.key().to_string(), entry);
        }
    }

    pub fn folder_has_unread(&self, folder: &GuildFolder) -> bool {
        folder.guild_ids.iter().any(|id| self.guild_has_unread(id))
    }

    pub fn set_message_history(&mut self, channel_id: String, mut messages: Vec<Message>) {
        messages.sort_by_key(|m| snowflake_value(&m.id));
        self.message_rows.remove(&channel_id);
        self.messages.insert(channel_id, messages.into_iter().map(std::sync::Arc::new).collect());
    }

    pub fn prepend_message_history(&mut self, channel_id: String, mut older: Vec<Message>) {
        older.sort_by_key(|m| snowflake_value(&m.id));
        self.message_rows.remove(&channel_id);
        let existing = self.messages.entry(channel_id).or_default();
        let mut combined: Vec<_> = older.into_iter().map(std::sync::Arc::new).collect();
        combined.append(existing);
        *existing = combined;
    }

    pub fn update_message(
        &mut self,
        channel_id: &str,
        id: &str,
        content: Option<String>,
        edited_timestamp: Option<String>,
        call: Option<rustcord_client::models::CallInfo>,
        poll: Option<rustcord_client::models::Poll>,
    ) {
        let Some(msg) = self.messages.get_mut(channel_id).and_then(|l| l.iter_mut().find(|m| m.id == id)) else { return };
        self.message_rows.remove(channel_id);
        let msg = std::sync::Arc::make_mut(msg);
        if let Some(content) = content {
            msg.content = content;
        }
        if edited_timestamp.is_some() {
            msg.edited_timestamp = edited_timestamp;
        }
        if call.is_some() {
            msg.call = call;
        }
        if poll.is_some() {
            msg.poll = poll;
        }
    }

    pub fn apply_poll_vote(&mut self, channel_id: &str, message_id: &str, user_id: &str, answer_id: u32, added: bool) {
        let is_me = self.current_user.as_ref().is_some_and(|u| u.id == user_id);
        let Some(msg) = self.messages.get_mut(channel_id).and_then(|l| l.iter_mut().find(|m| m.id == message_id)) else { return };
        let Some(poll) = std::sync::Arc::make_mut(msg).poll.as_mut() else { return };
        poll.apply_vote(answer_id, is_me, added);
        self.message_rows.remove(channel_id);
        if is_me {
            self.poll_views.remove(message_id);
        }
    }

    pub fn delete_message(&mut self, channel_id: &str, id: &str) {
        if let Some(list) = self.messages.get_mut(channel_id) {
            list.retain(|m| m.id != id);
            self.message_rows.remove(channel_id);
        }
    }

    pub fn request_stickers(&mut self, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        if !self.sticker_packs_requested {
            self.sticker_packs_requested = true;
            let _ = cmd_tx.send(crate::backend::UiCommand::LoadStickerPacks);
        }
        let mut guild_ids: Vec<String> = self.selected_guild.iter().chain(self.guilds.iter().map(|g| &g.id)).cloned().collect();
        guild_ids.retain(|id| !self.guild_stickers.contains_key(id) && self.guild_stickers_requested.insert(id.clone()));
        if !guild_ids.is_empty() {
            let _ = cmd_tx.send(crate::backend::UiCommand::LoadGuildStickers { guild_ids });
        }
    }

    fn find_sticker(&self, id: &str) -> Option<&rustcord_client::models::Sticker> {
        self.guild_stickers
            .values()
            .flatten()
            .chain(self.sticker_packs.iter().flat_map(|p| &p.stickers))
            .find(|s| s.id == id)
    }

    pub fn sticker_sections(&self, filter: &str) -> Vec<StickerSection<'_>> {
        let filter = filter.trim().to_lowercase();
        let frequent: Vec<&rustcord_client::models::Sticker> = FrequentlyUsed::ranked(&self.frequently_used.stickers)
            .into_iter()
            .filter_map(|id| self.find_sticker(id))
            .take(FREQUENT_STICKERS_SHOWN)
            .collect();
        let selected = self.selected_guild.as_deref();
        let guilds = selected
            .and_then(|id| self.guilds.iter().find(|g| g.id == id))
            .into_iter()
            .chain(self.guilds.iter().filter(|g| Some(g.id.as_str()) != selected))
            .filter_map(|g| self.guild_stickers.get(&g.id).map(|stickers| (g.id.clone(), g.name.as_str(), stickers.iter().collect::<Vec<_>>())));
        let packs = self.sticker_packs.iter().map(|pack| (format!("pack:{}", pack.id), pack.name.as_str(), pack.stickers.iter().collect()));
        let frequent = filter.is_empty().then(|| (FREQUENT_SECTION.to_string(), "Frequently used", frequent));
        frequent
            .into_iter()
            .chain(guilds)
            .chain(packs)
            .map(|(key, name, stickers)| StickerSection {
                key,
                name,
                stickers: stickers.into_iter().filter(|s| s.available && s.matches(&filter)).collect(),
            })
            .filter(|section| !section.stickers.is_empty())
            .collect()
    }

    pub fn record_sticker_use(&mut self, sticker_id: &str) {
        FrequentlyUsed::record(&mut self.frequently_used.stickers, sticker_id, chrono::Utc::now().timestamp());
        self.frequently_used.save();
    }

    pub fn record_emoji_use(&mut self, glyph: &str) {
        FrequentlyUsed::record(&mut self.frequently_used.emojis, glyph, chrono::Utc::now().timestamp());
        self.frequently_used.save();
    }

    pub fn frequent_emojis(&self) -> Vec<FrequentEmoji<'_>> {
        let custom = self.available_emojis();
        FrequentlyUsed::ranked(&self.frequently_used.emojis)
            .into_iter()
            .filter_map(|glyph| match custom_emoji_id(glyph) {
                Some(id) => custom.iter().find(|(_, e)| e.id == id).map(|(_, e)| FrequentEmoji::Custom(e)),
                None => emojis::get(glyph).map(FrequentEmoji::Unicode),
            })
            .take(FREQUENT_EMOJIS_SHOWN)
            .collect()
    }

    pub fn delete_messages(&mut self, channel_id: &str, ids: &[String]) {
        if let Some(list) = self.messages.get_mut(channel_id) {
            list.retain(|m| !ids.contains(&m.id));
            self.message_rows.remove(channel_id);
        }
    }

    pub fn upsert_guild_member(&mut self, guild_id: &str, mut member: rustcord_client::models::GuildMember) {
        if self.current_user.as_ref().is_some_and(|me| me.id == member.user.id) {
            self.my_guild_roles.insert(guild_id.to_string(), member.roles.clone());
        }
        self.known_users.insert(member.user.id.clone(), member.user.clone());
        let Some(members) = self.guild_members.get_mut(guild_id) else { return };
        match members.iter_mut().find(|m| m.user.id == member.user.id) {
            Some(existing) => {
                if member.joined_at.is_empty() {
                    member.joined_at = std::mem::take(&mut existing.joined_at);
                }
                *existing = member;
            }
            None => members.push(member),
        }
    }

    pub fn remove_guild_member(&mut self, guild_id: &str, user_id: &str) {
        if let Some(members) = self.guild_members.get_mut(guild_id) {
            members.retain(|m| m.user.id != user_id);
        }
    }

    pub fn upsert_role(&mut self, guild_id: &str, role: rustcord_client::models::Role) {
        let roles = self.guild_roles.entry(guild_id.to_string()).or_default();
        match roles.iter_mut().find(|r| r.id == role.id) {
            Some(existing) => *existing = role,
            None => roles.push(role),
        }
    }

    pub fn remove_role(&mut self, guild_id: &str, role_id: &str) {
        if let Some(roles) = self.guild_roles.get_mut(guild_id) {
            roles.retain(|r| r.id != role_id);
        }
        if let Some(mine) = self.my_guild_roles.get_mut(guild_id) {
            mine.retain(|r| r != role_id);
        }
        if let Some(members) = self.guild_members.get_mut(guild_id) {
            for member in members {
                member.roles.retain(|r| r != role_id);
            }
        }
        if let Some(settings) = self.server_settings.as_mut().filter(|s| s.guild_id == guild_id) {
            if settings.role_draft.as_ref().is_some_and(|d| d.role_id == role_id) {
                settings.role_draft = None;
            }
        }
    }

    pub fn upsert_relationship(&mut self, relationship: Relationship) {
        self.known_users.insert(relationship.user.id.clone(), relationship.user.clone());
        match self.relationships.iter_mut().find(|r| r.id == relationship.id) {
            Some(existing) => *existing = relationship,
            None => self.relationships.push(relationship),
        }
    }

    pub fn remove_relationship(&mut self, user_id: &str) {
        self.relationships.retain(|r| r.id != user_id);
    }

    pub fn ensure_invite(&mut self, code: &str, cmd_tx: &tokio::sync::mpsc::UnboundedSender<crate::backend::UiCommand>) {
        let now = std::time::Instant::now();
        if self.invites.get(code).is_some_and(|entry| !entry.needs_fetch(now)) {
            return;
        }
        self.invites.insert(
            code.to_string(),
            crate::invites::InviteEntry { state: crate::invites::InviteState::Loading, updated: now },
        );
        let _ = cmd_tx.send(crate::backend::UiCommand::ResolveInvite { code: code.to_string() });
    }

    pub fn add_joined_guild(&mut self, guild: Guild) {
        if !self.guilds.iter().any(|g| g.id == guild.id) {
            self.guilds.push(guild);
            self.reconcile_rail_order();
        }
    }

    pub fn sync_draft_channel(&mut self) {
        if self.draft_channel == self.selected_channel {
            return;
        }
        if let Some((_, draft)) = self.editing.take() {
            self.compose_buf = draft;
        }
        let current = std::mem::take(&mut self.compose_buf);
        if let Some(previous) = self.draft_channel.take() {
            if current.is_empty() {
                self.drafts.remove(&previous);
            } else {
                self.drafts.insert(previous, current);
            }
        }
        self.compose_buf = self.selected_channel.as_ref().and_then(|id| self.drafts.remove(id)).unwrap_or_default();
        self.reply_target = None;
        self.draft_channel = self.selected_channel.clone();
        self.compose_placeholder = self.placeholder_for_selected();
    }

    fn placeholder_for_selected(&self) -> String {
        let Some(channel_id) = self.selected_channel.as_deref() else { return String::new() };
        if let Some(dm) = self.dm_channels.iter().find(|c| c.id == channel_id) {
            return match (dm.kind, dm.recipients.first()) {
                (ChannelType::Dm, Some(user)) => format!("Message @{}", self.person_name(user)),
                _ => format!("Message {}", self.dm_title(dm)),
            };
        }
        match self.guild_channels.values().flatten().find(|c| c.id == channel_id).and_then(|c| c.name.as_deref()) {
            Some(name) => format!("Message #{name}"),
            None => "Message".to_string(),
        }
    }

    pub fn queue_attachment(&mut self, channel_id: &str, filename: String, source: AttachmentSource) -> bool {
        let queue = self.pending_attachments.entry(channel_id.to_string()).or_default();
        if queue.len() >= MAX_ATTACHMENTS {
            self.status_message = Some(format!("You can attach up to {MAX_ATTACHMENTS} files to one message."));
            return false;
        }
        self.next_attachment_id += 1;
        queue.push(PendingAttachment { id: self.next_attachment_id, filename, source });
        true
    }

    pub fn queue_attachment_path(&mut self, channel_id: &str, path: std::path::PathBuf) -> bool {
        let filename = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        self.queue_attachment(channel_id, filename, AttachmentSource::Path(path))
    }

    pub fn remove_attachment(&mut self, channel_id: &str, id: u64) {
        if let Some(queue) = self.pending_attachments.get_mut(channel_id) {
            queue.retain(|a| a.id != id);
            if queue.is_empty() {
                self.pending_attachments.remove(channel_id);
            }
        }
        self.attachment_previews_requested.remove(&id);
    }

    pub fn take_attachments(&mut self, channel_id: &str) -> Vec<PendingAttachment> {
        let taken = self.pending_attachments.remove(channel_id).unwrap_or_default();
        for attachment in &taken {
            self.attachment_previews_requested.remove(&attachment.id);
        }
        taken
    }

    pub fn start_upload(&mut self, filename: String) -> (u64, std::sync::Arc<rustcord_client::rest::UploadProgress>) {
        self.next_upload_id += 1;
        let progress = std::sync::Arc::new(rustcord_client::rest::UploadProgress::default());
        self.uploads.push(PendingUpload { id: self.next_upload_id, filename, progress: progress.clone() });
        (self.next_upload_id, progress)
    }

    pub fn toggle_mute(&mut self) {
        if self.self_deafened {
            self.self_deafened = false;
            self.self_muted = false;
        } else {
            self.self_muted = !self.self_muted;
        }
    }

    pub fn toggle_deafen(&mut self) {
        if self.self_deafened {
            self.self_deafened = false;
            self.self_muted = self.muted_before_deafen;
        } else {
            self.muted_before_deafen = self.self_muted;
            self.self_deafened = true;
            self.self_muted = true;
        }
    }

    pub fn relationship_with(&self, user_id: &str) -> Option<RelationshipType> {
        self.relationships.iter().find(|r| r.id == user_id || r.user.id == user_id).map(|r| r.kind)
    }

    pub fn note_history_page(&mut self, channel_id: &str, fetched: usize) {
        if fetched < crate::backend::HISTORY_PAGE_SIZE as usize {
            self.reached_start.insert(channel_id.to_string());
        } else {
            self.reached_start.remove(channel_id);
        }
    }

    pub fn rows_for(&mut self, channel_id: &str) -> std::sync::Arc<crate::message_rows::ChannelRows> {
        let today = crate::timefmt::local_today();
        let format = crate::timefmt::TimeFormat::resolve(self.clock_24h);
        if let Some(rows) = self.message_rows.get(channel_id).filter(|rows| !rows.is_stale(today, format)) {
            return rows.clone();
        }
        let messages = self.messages.get(channel_id).map(Vec::as_slice).unwrap_or(&[]);
        let me = self.current_user.as_ref().map(|u| u.id.as_str()).unwrap_or_default();
        let peer = self
            .dm_channels
            .iter()
            .find(|c| c.id == channel_id && c.kind == ChannelType::Dm)
            .and_then(|c| c.recipients.first())
            .map(|u| u.global_name.as_deref().filter(|n| !n.is_empty()).unwrap_or(&u.username));
        let rows = std::sync::Arc::new(crate::message_rows::ChannelRows::build(messages, &chrono::Local, today, format, me, peer));
        self.message_rows.insert(channel_id.to_string(), rows.clone());
        rows
    }

    pub fn last_message_timestamp(&self, channel_id: &str) -> Option<&str> {
        self.messages.get(channel_id)?.last().map(|m| m.timestamp.as_str())
    }

    pub fn active_messages(&self) -> &[std::sync::Arc<Message>] {
        self.selected_channel
            .as_ref()
            .and_then(|id| self.messages.get(id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn searchable_authors(&self, guild_id: Option<&str>) -> Vec<(String, String)> {
        let mut seen = std::collections::HashSet::new();
        let mut users: Vec<(String, String)> = Vec::new();
        let push = |id: &str, name: String, seen: &mut std::collections::HashSet<String>, out: &mut Vec<(String, String)>| {
            if seen.insert(id.to_string()) {
                out.push((id.to_string(), name));
            }
        };

        if let Some(me) = &self.current_user {
            let name = me.global_name.clone().unwrap_or_else(|| me.username.clone());
            push(&me.id, name, &mut seen, &mut users);
        }

        match guild_id {
            Some(guild_id) => {
                if let Some(members) = self.guild_members.get(guild_id) {
                    for member in members {
                        let name = member
                            .nick
                            .clone()
                            .or_else(|| member.user.global_name.clone())
                            .unwrap_or_else(|| member.user.username.clone());
                        push(&member.user.id, name, &mut seen, &mut users);
                    }
                }
            }
            None => {
                if let Some(channel_id) = &self.selected_channel {
                    if let Some(dm) = self.dm_channels.iter().find(|c| &c.id == channel_id) {
                        for user in &dm.recipients {
                            let name = user.global_name.clone().unwrap_or_else(|| user.username.clone());
                            push(&user.id, name, &mut seen, &mut users);
                        }
                    }
                }
            }
        }

        if let Some(channel_id) = &self.selected_channel {
            if let Some(messages) = self.messages.get(channel_id) {
                for message in messages {
                    let name = message
                        .author
                        .global_name
                        .clone()
                        .unwrap_or_else(|| message.author.username.clone());
                    push(&message.author.id, name, &mut seen, &mut users);
                }
            }
        }

        users.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        users
    }

    pub fn mentionable_users_for_active_channel(&self) -> Vec<&User> {
        let Some(channel_id) = &self.selected_channel else { return Vec::new() };
        let mut seen = std::collections::HashSet::new();
        let mut users = Vec::new();
        if let Some(dm) = self.dm_channels.iter().find(|c| &c.id == channel_id) {
            for user in &dm.recipients {
                if seen.insert(user.id.clone()) {
                    users.push(user);
                }
            }
        }
        if let Some(messages) = self.messages.get(channel_id) {
            for message in messages {
                if seen.insert(message.author.id.clone()) {
                    users.push(&message.author);
                }
            }
        }
        users
    }

    pub fn friend_nickname(&self, user_id: &str) -> Option<&str> {
        self.relationships.iter()
            .find(|r| r.user.id == user_id)
            .and_then(|r| r.nickname.as_deref())
            .filter(|nickname| !nickname.trim().is_empty())
    }

    pub fn person_name(&self, user: &User) -> String {
        self.friend_nickname(&user.id).map(str::to_string).unwrap_or_else(|| user.global_name.clone().unwrap_or_else(|| user.username.clone()))
    }

    pub fn dm_title(&self, dm: &Channel) -> String {
        if dm.kind == ChannelType::GroupDm && dm.name.as_deref().is_some_and(|name| !name.trim().is_empty()) {
            return Self::dm_display_name(dm);
        }
        match dm.kind {
            ChannelType::GroupDm if !dm.recipients.is_empty() => dm.recipients.iter().map(|u| self.person_name(u)).collect::<Vec<_>>().join(", "),
            ChannelType::Dm if !dm.recipients.is_empty() => self.person_name(&dm.recipients[0]),
            _ => Self::dm_display_name(dm),
        }
    }

    pub fn message_requests(&self) -> Vec<&Channel> {
        let mut requests: Vec<&Channel> = self.dm_channels.iter().filter(|dm| dm.is_message_request || dm.is_spam).collect();
        requests.sort_by_key(|dm| std::cmp::Reverse(dm.last_message_id.as_deref().map(snowflake_value).unwrap_or(0)));
        requests
    }

    pub fn is_message_request(&self, channel_id: &str) -> bool {
        self.dm_channels.iter().any(|dm| dm.id == channel_id && (dm.is_message_request || dm.is_spam))
    }

    pub fn dm_display_name(dm: &Channel) -> String {
        if dm.kind == ChannelType::GroupDm {
            if let Some(name) = dm.name.as_deref().filter(|name| !name.trim().is_empty()) {
                return name.to_string();
            }
            let participants = dm.recipients.iter()
                .map(|u| u.global_name.clone().unwrap_or_else(|| u.username.clone()))
                .collect::<Vec<_>>();
            if !participants.is_empty() {
                return participants.join(", ");
            }
        }
        dm.recipients
            .first()
            .map(|u| u.global_name.clone().unwrap_or_else(|| u.username.clone()))
            .or_else(|| dm.name.clone().filter(|name| !name.trim().is_empty()))
            .unwrap_or_else(|| dm.id.clone())
    }

    pub fn filtered_dm_channels(&self) -> Vec<&Channel> {
        let query = self.dm_search.trim().to_lowercase();
        let mut dms: Vec<&Channel> = self
            .dm_channels
            .iter()
            .filter(|dm| !dm.is_message_request && !dm.is_spam)
            .filter(|dm| {
                query.is_empty()
                    || self.dm_title(dm).to_lowercase().contains(&query)
                    || dm.recipients.iter().any(|u| {
                        u.username.to_lowercase().contains(&query)
                            || u.global_name.as_deref().is_some_and(|name| name.to_lowercase().contains(&query))
                    })
            })
            .collect();
        dms.sort_by_key(|dm| {
            std::cmp::Reverse(dm.last_message_id.as_deref().map(snowflake_value).unwrap_or(0))
        });
        dms
    }

    pub fn friends(&self) -> Vec<&Relationship> {
        let query = self.dm_search.trim().to_lowercase();
        self.relationships
            .iter()
            .filter(|r| r.kind == RelationshipType::Friend)
            .filter(|r| {
                query.is_empty()
                    || r.user.username.to_lowercase().contains(&query)
                    || r.user
                        .global_name
                        .as_deref()
                        .is_some_and(|n| n.to_lowercase().contains(&query))
            })
            .collect()
    }

    pub fn audio_settings(&self) -> crate::settings::Settings {
        crate::settings::Settings {
            mic_gain: Some(self.mic_gain),
            denoise: self.denoise,
            echo_cancel: Some(self.echo_cancel),
            user_volumes: self.user_volumes.clone(),
            keybinds: self.keybinds.to_map(),
            clock_24h: self.clock_24h,
            self_mute: self.self_muted,
            self_deaf: self.self_deafened,
            camera_device: self.camera_device.clone(),
            close_to_tray: Some(self.close_to_tray),
            share_game: Some(self.share_game),
            sound_volume: Some(self.sound_volume),
            call_sounds: Some(self.call_sounds),
            stream_sounds: Some(self.stream_sounds),
            message_sounds: Some(self.message_sounds),
            luna_enabled: Some(self.luna_enabled),
            luna_plugins: self.luna_plugins.clone(),
            update_channel: Some(self.update_channel.key().to_string()),
            ..Default::default()
        }
    }

    pub fn sync_ringtone(&mut self) {
        let ringing = !self.incoming_calls.is_empty();
        if ringing != self.ringing {
            self.ringing = ringing;
            rustcord_client::sounds::set_ringing(ringing);
        }
    }

    pub fn voice_state_sounds(&self, voice_state: &rustcord_client::models::VoiceState) -> Vec<Sound> {
        let Some((_, my_channel)) = &self.connected_voice_channel else { return Vec::new() };
        if self.current_user.as_ref().is_some_and(|u| u.id == voice_state.user_id) || self.self_deafened {
            return Vec::new();
        }
        if self.voice_joined_at.is_none_or(|t| t.elapsed() < std::time::Duration::from_secs(2)) {
            return Vec::new();
        }
        let previous = self
            .voice_channel_states
            .values()
            .flatten()
            .find(|s| s.user_id == voice_state.user_id && s.channel_id.as_ref() == Some(my_channel));
        let is_in = voice_state.channel_id.as_ref() == Some(my_channel);
        let sound = match (previous, is_in) {
            (None, true) if self.call_sounds => Some(Sound::Join),
            (Some(_), false) if self.call_sounds => Some(Sound::Leave),
            (Some(previous), true) if self.stream_sounds => match (previous.self_stream, voice_state.self_stream) {
                (Some(true), Some(false)) => Some(Sound::StreamStop),
                (before, Some(true)) if before != Some(true) => Some(Sound::StreamStart),
                _ => None,
            },
            (None, true) if self.stream_sounds && voice_state.self_stream == Some(true) => Some(Sound::StreamStart),
            _ => None,
        };
        sound.into_iter().collect()
    }

    pub fn viewer_sounds(&self, stream_key: &str, viewer_ids: &[String]) -> Vec<Sound> {
        let Some(me) = self.current_user.as_ref().map(|u| u.id.as_str()) else { return Vec::new() };
        let mine = stream_key.rsplit(':').next() == Some(me);
        let watched = self.watching_stream.as_deref() == Some(stream_key);
        if !self.stream_sounds || self.self_deafened || !(mine || watched) {
            return Vec::new();
        }
        let Some(before) = self.stream_viewers.get(stream_key) else { return Vec::new() };
        let owner = stream_key.rsplit(':').next().unwrap_or_default();
        let others = |ids: &[String], id: &String| id != me && id != owner && !ids.contains(id);
        let mut sounds = Vec::new();
        if viewer_ids.iter().any(|id| others(before, id)) {
            sounds.push(Sound::ViewerJoin);
        }
        if before.iter().any(|id| others(viewer_ids, id)) {
            sounds.push(Sound::ViewerLeave);
        }
        sounds
    }

    pub fn apply_voice_state(&mut self, voice_state: rustcord_client::models::VoiceState) {
        if let Some(user) = voice_state.member.as_ref().and_then(|m| m.user.clone()) {
            self.known_users.insert(voice_state.user_id.clone(), user);
        }
        #[cfg(feature = "screenshare")]
        {
            if voice_state.channel_id.is_none() || voice_state.self_stream == Some(false) {
                self.active_streams.remove(&voice_state.user_id);
                if self.unwatching_stream.as_deref().is_some_and(|key| key.ends_with(&format!(":{}", voice_state.user_id))) {
                    self.unwatching_stream = None;
                }
            } else if voice_state.self_stream == Some(true) {
                if let Some(channel_id) = &voice_state.channel_id {
                    let stream_key = match &voice_state.guild_id {
                        Some(guild_id) => format!("guild:{guild_id}:{channel_id}:{}", voice_state.user_id),
                        None => format!("call:{channel_id}:{}", voice_state.user_id),
                    };
                    self.active_streams.insert(voice_state.user_id.clone(), stream_key);
                }
            }
        }
        let Some(guild_id) = voice_state.guild_id.clone().or_else(|| voice_state.channel_id.clone()) else {
            for states in self.voice_channel_states.values_mut() {
                states.retain(|s| s.user_id != voice_state.user_id);
            }
            return;
        };
        let states = self.voice_channel_states.entry(guild_id).or_default();
        states.retain(|s| s.user_id != voice_state.user_id);
        if voice_state.channel_id.is_some() {
            states.push(voice_state);
        }
    }

    pub fn shows_call_timer(&self) -> bool {
        let Some(guild_id) = &self.selected_guild else { return false };
        self.voice_channel_states.get(guild_id).is_some_and(|states| {
            states.iter().any(|state| state.channel_id.as_ref().is_some_and(|id| self.voice_started.contains_key(id)))
        })
    }

    pub fn voice_channels_for_selected_guild(&self) -> Vec<&Channel> {
        let Some(guild_id) = &self.selected_guild else { return Vec::new() };
        let Some(channels) = self.guild_channels.get(guild_id) else { return Vec::new() };
        let mut voice: Vec<&Channel> = channels
            .iter()
            .filter(|c| matches!(c.kind, ChannelType::GuildVoice | ChannelType::GuildStageVoice))
            .collect();
        voice.sort_by_key(|c| c.position.unwrap_or(i32::MAX));
        voice
    }

    pub fn connected_voice_server_name(&self) -> Option<String> {
        let (guild_id, _) = self.connected_voice_channel.as_ref()?;
        let guild_id = guild_id.as_deref()?;
        self.guilds.iter().find(|g| g.id == guild_id).map(|g| g.name.clone())
    }

    pub fn connected_voice_channel_name(&self) -> Option<String> {
        let (_, channel_id) = self.connected_voice_channel.as_ref()?;
        if let Some(dm) = self.dm_channels.iter().find(|c| &c.id == channel_id) {
            let names: Vec<String> = dm.recipients.iter().map(|u| u.global_name.clone().unwrap_or_else(|| u.username.clone())).collect();
            return Some(dm.name.clone().unwrap_or_else(|| names.join(", ")));
        }
        for channels in self.guild_channels.values() {
            if let Some(channel) = channels.iter().find(|c| &c.id == channel_id) {
                return Some(channel.name.clone().unwrap_or_else(|| channel.id.clone()));
            }
        }
        Some(channel_id.clone())
    }

    pub fn voice_occupancy(&self, guild_id: &str, channel: &Channel) -> Option<(usize, u32)> {
        let limit = channel.voice_capacity()?;
        Some((self.members_in_voice_channel(guild_id, &channel.id).len(), limit))
    }

    pub fn voice_channel_blocks_join(&self, guild_id: &str, channel: &Channel) -> bool {
        let Some((occupants, limit)) = self.voice_occupancy(guild_id, channel) else { return false };
        let full = occupants >= limit as usize;
        let bypass = self.current_user.is_none() || self.has_channel_permission(guild_id, channel, rustcord_client::permissions::MOVE_MEMBERS);
        full && !bypass
    }

    pub fn members_in_voice_channel(&self, guild_id: &str, channel_id: &str) -> Vec<&rustcord_client::models::VoiceState> {
        let Some(states) = self.voice_channel_states.get(guild_id) else { return Vec::new() };
        states.iter().filter(|s| s.channel_id.as_deref() == Some(channel_id)).collect()
    }

    pub fn voice_state_display_name(&self, voice_state: &rustcord_client::models::VoiceState) -> String {
        let name = voice_state.display_name();
        if name != voice_state.user_id {
            return name;
        }
        if let Some(user) = self.known_users.get(&voice_state.user_id) {
            return user.global_name.clone().unwrap_or_else(|| user.username.clone());
        }
        name
    }

    pub fn set_voice_speaking(&mut self, user_id: String, speaking: bool) {
        if speaking {
            self.voice_speaking_users.insert(user_id);
        } else {
            self.voice_speaking_users.remove(&user_id);
        }
    }

    pub fn my_base_permissions(&self, guild_id: &str) -> u64 {
        let Some(roles) = self.guild_roles.get(guild_id) else { return 0 };
        let my_role_ids = self.my_guild_roles.get(guild_id).map(Vec::as_slice).unwrap_or(&[]);
        rustcord_client::permissions::compute_base_permissions(my_role_ids, guild_id, roles)
    }

    pub fn can_view_channel(&self, guild_id: &str, channel: &Channel) -> bool {
        if self.current_user.is_none() || self.guild_roles.get(guild_id).is_none() {
            return true;
        }
        self.has_channel_permission(guild_id, channel, rustcord_client::permissions::VIEW_CHANNEL)
    }

    pub fn is_guild_owner(&self, guild_id: &str) -> bool {
        let Some(me) = &self.current_user else { return false };
        self.guilds.iter().any(|g| g.id == guild_id && g.owner_id.as_deref() == Some(me.id.as_str()))
    }

    pub fn server_settings_allowed(&self, guild_id: &str, category: ServerSettingsCategory) -> bool {
        use rustcord_client::permissions::{BAN_MEMBERS, CREATE_EXPRESSIONS, KICK_MEMBERS, MANAGE_EXPRESSIONS, MANAGE_GUILD, MANAGE_ROLES, VIEW_AUDIT_LOG};
        match category {
            ServerSettingsCategory::Profile | ServerSettingsCategory::Invites => self.has_guild_permission(guild_id, MANAGE_GUILD),
            ServerSettingsCategory::Roles => self.has_guild_permission(guild_id, MANAGE_ROLES),
            ServerSettingsCategory::Emoji | ServerSettingsCategory::Stickers => {
                self.has_guild_permission(guild_id, MANAGE_EXPRESSIONS) || self.has_guild_permission(guild_id, CREATE_EXPRESSIONS)
            }
            ServerSettingsCategory::AuditLog => self.has_guild_permission(guild_id, VIEW_AUDIT_LOG),
            ServerSettingsCategory::Members => self.has_guild_permission(guild_id, KICK_MEMBERS) || self.has_guild_permission(guild_id, BAN_MEMBERS),
            ServerSettingsCategory::Bans => self.has_guild_permission(guild_id, BAN_MEMBERS),
            ServerSettingsCategory::Delete => self.is_guild_owner(guild_id),
        }
    }

    pub fn has_guild_permission(&self, guild_id: &str, bit: u64) -> bool {
        self.is_guild_owner(guild_id) || rustcord_client::permissions::has_permission(self.my_base_permissions(guild_id), bit)
    }

    pub fn has_channel_permission(&self, guild_id: &str, channel: &Channel, bit: u64) -> bool {
        let channel = match channel.parent_id.as_deref().filter(|_| channel.is_thread()) {
            Some(parent_id) => self.find_guild_channel(parent_id).unwrap_or(channel),
            None => channel,
        };
        let Some(me) = &self.current_user else { return false };
        if self.is_guild_owner(guild_id) {
            return true;
        }
        let my_role_ids = self.my_guild_roles.get(guild_id).map(Vec::as_slice).unwrap_or(&[]);
        let permissions = rustcord_client::permissions::compute_channel_permissions(
            self.my_base_permissions(guild_id),
            &me.id,
            my_role_ids,
            guild_id,
            &channel.permission_overwrites,
        );
        rustcord_client::permissions::has_permission(permissions, bit)
    }

    fn my_top_role_position(&self, guild_id: &str) -> i32 {
        let Some(roles) = self.guild_roles.get(guild_id) else { return 0 };
        let mine = self.my_guild_roles.get(guild_id).map(Vec::as_slice).unwrap_or(&[]);
        roles.iter().filter(|r| mine.contains(&r.id)).map(|r| r.position).max().unwrap_or(0)
    }

    pub fn can_edit_role(&self, guild_id: &str, role: &rustcord_client::models::Role) -> bool {
        self.is_guild_owner(guild_id)
            || (self.has_guild_permission(guild_id, rustcord_client::permissions::MANAGE_ROLES) && role.position < self.my_top_role_position(guild_id))
    }

    pub fn assignable_roles(&self, guild_id: &str) -> Vec<&rustcord_client::models::Role> {
        let Some(roles) = self.guild_roles.get(guild_id) else { return Vec::new() };
        let owner = self.is_guild_owner(guild_id);
        let my_top = self.my_top_role_position(guild_id);
        let mut assignable: Vec<_> = roles
            .iter()
            .filter(|r| r.id != guild_id && !r.managed && (owner || r.position < my_top))
            .collect();
        assignable.sort_by(|a, b| b.position.cmp(&a.position));
        assignable
    }

    pub fn set_member_role(&mut self, guild_id: &str, user_id: &str, role_id: &str, add: bool) {
        let Some(member) = self.guild_members.get_mut(guild_id).and_then(|m| m.iter_mut().find(|m| m.user.id == user_id)) else {
            return;
        };
        member.roles.retain(|r| r != role_id);
        if add {
            member.roles.push(role_id.to_string());
        }
        if self.current_user.as_ref().is_some_and(|me| me.id == user_id) {
            self.my_guild_roles.insert(guild_id.to_string(), member.roles.clone());
        }
    }

    pub fn grouped_channels_for_selected_guild(&self) -> Vec<ChannelGroup<'_>> {
        let Some(guild_id) = &self.selected_guild else { return Vec::new() };
        let Some(channels) = self.guild_channels.get(guild_id) else { return Vec::new() };

        let include_hidden = self.show_hidden_channels;
        let mut categories: Vec<&Channel> = channels
            .iter()
            .filter(|c| c.kind == ChannelType::GuildCategory)
            .filter(|c| include_hidden || self.can_view_channel(guild_id, c))
            .collect();
        categories.sort_by_key(|c| c.position.unwrap_or(i32::MAX));

        let text_channels = |parent_id: Option<&str>| -> Vec<(&Channel, bool)> {
            let mut matching: Vec<(&Channel, bool)> = channels
                .iter()
                .filter(|c| matches!(c.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement | ChannelType::GuildForum | ChannelType::GuildMedia))
                .filter(|c| c.parent_id.as_deref() == parent_id)
                .map(|c| (c, self.can_view_channel(guild_id, c)))
                .filter(|(_, visible)| include_hidden || *visible)
                .collect();
            matching.sort_by_key(|(c, _)| c.position.unwrap_or(i32::MAX));
            matching
        };

        let mut groups = Vec::new();
        let uncategorized = text_channels(None);
        if !uncategorized.is_empty() {
            groups.push(ChannelGroup { name: None, channels: uncategorized });
        }
        for category in categories {
            let channels = text_channels(Some(&category.id));
            if !channels.is_empty() {
                groups.push(ChannelGroup {
                    name: Some(category.name.as_deref().unwrap_or("Category")),
                    channels,
                });
            }
        }
        groups
    }
}


pub fn apply_reaction_to(
    reactions: &mut Vec<rustcord_client::models::Reaction>,
    emoji: rustcord_client::models::ReactionEmoji,
    is_me: bool,
    added: bool,
) {
    let key = emoji.key();
    let existing = reactions.iter().position(|r| r.emoji.key() == key);
    match (existing, added) {
        (Some(idx), true) => {
            reactions[idx].count += 1;
            if is_me {
                reactions[idx].me = true;
            }
        }
        (None, true) => reactions.push(rustcord_client::models::Reaction { emoji, count: 1, me: is_me }),
        (Some(idx), false) => {
            reactions[idx].count = reactions[idx].count.saturating_sub(1);
            if is_me {
                reactions[idx].me = false;
            }
            if reactions[idx].count == 0 {
                reactions.remove(idx);
            }
        }
        (None, false) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcord_client::gateway::ChannelReadState;

    fn search_page(total: u32, offset: u32) -> SearchState {
        SearchState {
            scope: crate::backend::SearchScope::Guild { guild_id: "g".into() },
            query: "q".into(),
            filters: Default::default(),
            offset,
            total,
            results: Vec::new(),
            status: SearchStatus::Ready,
        }
    }

    #[test]
    fn a_partial_last_page_still_counts_as_a_page() {
        let search = search_page(26, 0);
        assert_eq!(search.pages(), 2);
        assert!(search.has_next_page());
    }

    #[test]
    fn an_exactly_full_page_has_no_next_page() {
        let search = search_page(25, 0);
        assert_eq!(search.pages(), 1);
        assert!(!search.has_next_page());
    }

    #[test]
    fn the_last_page_of_many_has_no_next_page() {
        let search = search_page(60, 50);
        assert_eq!(search.page(), 2);
        assert_eq!(search.pages(), 3);
        assert!(!search.has_next_page());
    }

    #[test]
    fn a_middle_page_has_a_next_page() {
        let search = search_page(60, 25);
        assert_eq!(search.page(), 1);
        assert!(search.has_next_page());
    }

    #[test]
    fn an_empty_result_set_has_no_pages() {
        let search = search_page(0, 0);
        assert_eq!(search.pages(), 0);
        assert!(!search.has_next_page());
    }

    fn remote_with_mentions(channel_id: &str, last_message_id: &str, mention_count: u32) -> ChannelReadState {
        ChannelReadState {
            channel_id: channel_id.into(),
            last_message_id: last_message_id.into(),
            mention_count,
        }
    }

    fn test_user(id: &str, username: &str, global: Option<&str>) -> User {
        User {
            id: id.into(),
            username: username.into(),
            global_name: global.map(str::to_string),
            discriminator: "0".into(),
            avatar: None,
            bot: false,
            primary_guild: None,
        }
    }

    fn test_member(id: &str, username: &str, nick: Option<&str>) -> rustcord_client::models::GuildMember {
        rustcord_client::models::GuildMember {
            user: test_user(id, username, None),
            nick: nick.map(str::to_string),
            roles: Vec::new(),
            joined_at: "2026-01-01T00:00:00+00:00".into(),
            communication_disabled_until: None,
        }
    }

    fn test_role(id: &str, permissions: u64) -> rustcord_client::models::Role {
        rustcord_client::models::Role { id: id.into(), name: id.into(), permissions, position: 1, color: 0, managed: false, hoist: false, mentionable: false }
    }

    #[test]
    fn a_role_update_changes_channel_visibility_live() {
        let view = rustcord_client::permissions::VIEW_CHANNEL;
        let mut state = AppState { current_user: Some(test_user("me", "me", None)), ..Default::default() };
        state.guild_roles.insert("g".into(), vec![test_role("g", view)]);
        let channel = test_channel("c", "g");
        assert!(state.can_view_channel("g", &channel));
        state.upsert_role("g", test_role("g", 0));
        assert!(!state.can_view_channel("g", &channel));
        state.upsert_role("g", test_role("g", view));
        assert!(state.can_view_channel("g", &channel));
    }

    #[test]
    fn my_own_member_update_replaces_my_roles() {
        let mut state = AppState { current_user: Some(test_user("me", "me", None)), ..Default::default() };
        state.my_guild_roles.insert("g".into(), vec!["old".into()]);
        let mut me = test_member("me", "me", None);
        me.roles = vec!["new".into()];
        state.upsert_guild_member("g", me);
        assert_eq!(state.my_guild_roles["g"], ["new"]);
    }

    #[test]
    fn member_update_keeps_joined_at_when_the_event_omits_it() {
        let mut state = AppState::default();
        state.guild_members.insert("g".into(), vec![test_member("1", "ada", None)]);
        let mut update = test_member("1", "ada", Some("Countess"));
        update.joined_at = String::new();
        state.upsert_guild_member("g", update);
        let members = &state.guild_members["g"];
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].nick.as_deref(), Some("Countess"));
        assert_eq!(members[0].joined_at, "2026-01-01T00:00:00+00:00");
    }

    #[test]
    fn member_events_do_not_create_an_unloaded_member_list() {
        let mut state = AppState::default();
        state.upsert_guild_member("g", test_member("1", "ada", None));
        assert!(!state.guild_members.contains_key("g"));
    }

    #[test]
    fn deleting_a_role_strips_it_from_everyone() {
        let mut state = AppState::default();
        state.guild_roles.insert("g".into(), vec![test_role("r", 0), test_role("s", 0)]);
        state.my_guild_roles.insert("g".into(), vec!["r".into(), "s".into()]);
        let mut member = test_member("1", "ada", None);
        member.roles = vec!["r".into()];
        state.guild_members.insert("g".into(), vec![member]);
        state.remove_role("g", "r");
        assert_eq!(state.guild_roles["g"].len(), 1);
        assert_eq!(state.my_guild_roles["g"], ["s"]);
        assert!(state.guild_members["g"][0].roles.is_empty());
    }

    #[test]
    fn relationships_upsert_by_id_and_remove() {
        use rustcord_client::models::{Relationship, RelationshipType};
        let mut state = AppState::default();
        let request = Relationship { id: "1".into(), kind: RelationshipType::IncomingRequest, user: test_user("1", "ada", None), since: None, nickname: None };
        state.upsert_relationship(request.clone());
        state.upsert_relationship(Relationship { kind: RelationshipType::Friend, ..request });
        assert_eq!(state.relationships.len(), 1);
        assert_eq!(state.relationships[0].kind, RelationshipType::Friend);
        state.remove_relationship("1");
        assert!(state.relationships.is_empty());
    }

    fn settings(json: serde_json::Value) -> rustcord_client::models::GuildSettings {
        serde_json::from_value(json).unwrap()
    }

    fn incoming(guild_id: Option<&str>, channel_id: &str, mentions_me: bool) -> Message {
        let mentions = if mentions_me { serde_json::json!([{ "id": "me", "username": "me", "discriminator": "0" }]) } else { serde_json::json!([]) };
        serde_json::from_value(serde_json::json!({
            "id": "1", "channel_id": channel_id, "guild_id": guild_id,
            "author": { "id": "them", "username": "them", "discriminator": "0" },
            "content": "hi", "timestamp": "2026-11-08T12:00:00+00:00", "edited_timestamp": null,
            "mentions": mentions
        }))
        .unwrap()
    }

    fn noon() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-11-08T12:00:00+00:00").unwrap().with_timezone(&chrono::Utc)
    }

    fn notifying_state() -> AppState {
        let mut state = AppState { current_user: Some(test_user("me", "me", None)), ..Default::default() };
        let mut child = test_channel("c", "general");
        child.parent_id = Some("cat".into());
        state.guild_channels.insert("g".into(), vec![child]);
        state
    }

    #[test]
    fn live_dms_and_mentions_raise_the_badge_unless_open() {
        let mut state = notifying_state();
        state.record_incoming_mention(&incoming(None, "dm", false), false);
        state.record_incoming_mention(&incoming(None, "dm", false), false);
        state.record_incoming_mention(&incoming(Some("g"), "c", false), false);
        state.record_incoming_mention(&incoming(Some("g"), "c", true), false);
        state.record_incoming_mention(&incoming(Some("g"), "c", true), true);
        assert_eq!(state.mention_count("dm"), 2);
        assert_eq!(state.mention_count("c"), 1);
    }

    #[test]
    fn without_settings_guilds_notify_on_mentions_and_dms_always() {
        let state = notifying_state();
        assert!(state.should_notify(&incoming(None, "dm", false), noon()));
        assert!(!state.should_notify(&incoming(Some("g"), "c", false), noon()));
        assert!(state.should_notify(&incoming(Some("g"), "c", true), noon()));
    }

    #[test]
    fn a_muted_guild_is_silent_until_the_mute_expires() {
        let mut state = notifying_state();
        state.apply_guild_settings(vec![settings(serde_json::json!({
            "guild_id": "g", "muted": true, "mute_config": { "end_time": "2026-11-08T13:00:00+00:00", "selected_time_window": 3600 }
        }))]);
        assert!(!state.should_notify(&incoming(Some("g"), "c", true), noon()));
        let later = noon() + chrono::Duration::hours(2);
        assert!(state.should_notify(&incoming(Some("g"), "c", true), later));
    }

    #[test]
    fn a_category_mute_or_level_applies_to_its_channels() {
        let mut state = notifying_state();
        state.apply_guild_settings(vec![settings(serde_json::json!({
            "guild_id": "g", "message_notifications": 2,
            "channel_overrides": [{ "channel_id": "cat", "message_notifications": 0 }]
        }))]);
        assert!(state.should_notify(&incoming(Some("g"), "c", false), noon()));
        state.apply_guild_settings(vec![settings(serde_json::json!({
            "guild_id": "g", "channel_overrides": [{ "channel_id": "cat", "muted": true }]
        }))]);
        assert!(state.is_channel_muted(Some("g"), "c", noon()));
        assert!(!state.channel_mute_is_direct(Some("g"), "c", noon()));
        assert!(!state.should_notify(&incoming(Some("g"), "c", true), noon()));
    }

    #[test]
    fn message_requests_stay_out_of_the_dm_list_and_never_notify() {
        let mut state = notifying_state();
        let dm = |id: &str, request: bool| -> Channel {
            serde_json::from_value(serde_json::json!({ "id": id, "type": 1, "recipients": [], "is_message_request": request })).unwrap()
        };
        state.dm_channels = vec![dm("dm", false), dm("req", true)];
        assert!(state.should_notify(&incoming(None, "dm", false), noon()));
        assert!(!state.should_notify(&incoming(None, "req", false), noon()));
        assert_eq!(state.filtered_dm_channels().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["dm"]);
        assert_eq!(state.message_requests().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["req"]);
        assert_eq!(state.composer_block("req"), Some("Accept this message request to reply."));
    }

    #[test]
    fn friend_nicknames_name_the_dm() {
        let mut state = notifying_state();
        let ada = test_user("1", "ada", Some("Ada"));
        state.relationships.push(Relationship { id: "1".into(), kind: RelationshipType::Friend, user: ada.clone(), since: None, nickname: Some("bestie".into()) });
        let dm: Channel = serde_json::from_value(serde_json::json!({ "id": "d", "type": 1, "recipients": [ada] })).unwrap();
        assert_eq!(state.dm_title(&dm), "bestie");
        assert_eq!(AppState::dm_display_name(&dm), "Ada");
    }

    fn voice(user: &str, channel: Option<&str>, streaming: bool) -> rustcord_client::models::VoiceState {
        serde_json::from_value(serde_json::json!({
            "guild_id": "g", "channel_id": channel, "user_id": user, "session_id": "s", "self_stream": streaming
        }))
        .unwrap()
    }

    fn in_call() -> AppState {
        let mut state = notifying_state();
        state.call_sounds = true;
        state.stream_sounds = true;
        state.connected_voice_channel = Some((Some("g".into()), "vc".into()));
        state.voice_joined_at = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(10));
        state.apply_voice_state(voice("2", Some("vc"), false));
        state
    }

    #[test]
    fn your_own_presence_merges_this_client_with_your_other_sessions() {
        let mut state = notifying_state();
        let me = state.current_user.as_ref().unwrap().id.clone();
        let activity = |kind: u8, name: &str| -> rustcord_client::models::Activity {
            serde_json::from_value(serde_json::json!({ "type": kind, "name": name })).unwrap()
        };
        state.own_local_activities = vec![activity(0, "Celeste"), activity(4, "Custom Status")];
        state.own_session_activities = vec![activity(0, "Celeste"), activity(2, "Spotify")];
        state.refresh_own_presence();
        let names: Vec<_> = state.presences[&me].activities.iter().map(|a| a.name.clone()).collect();
        assert_eq!(names, ["Custom Status", "Celeste", "Spotify"]);
        assert_eq!(state.activity_for(&me).as_deref(), Some(state.presences[&me].activities[1].summary_title().as_str()));
    }

    #[test]
    fn saved_status_settings_seed_the_presence_once_and_drop_expired_custom_status() {
        use rustcord_client::user_settings::StatusSettings;
        let mut state = notifying_state();
        let seeded = state.apply_status_settings(None, 0);
        assert_eq!(seeded, Some(("online".into(), None)));
        assert_eq!(state.apply_status_settings(None, 0), None);
        let settings = StatusSettings { status: Some("dnd".into()), custom_text: Some("busy".into()), custom_expires_at_ms: Some(1_000) };
        assert_eq!(state.apply_status_settings(Some(settings.clone()), 500), Some(("dnd".into(), Some("busy".into()))));
        assert_eq!(state.my_status, rustcord_client::models::PresenceStatus::Dnd);
        assert_eq!(state.custom_status_input, "busy");
        assert_eq!(state.apply_status_settings(Some(settings), 2_000), Some(("dnd".into(), None)));
        assert!(state.custom_status_input.is_empty());
    }

    #[test]
    fn people_coming_and_going_in_your_call_make_sounds() {
        let state = in_call();
        assert_eq!(state.voice_state_sounds(&voice("3", Some("vc"), false)), vec![Sound::Join]);
        assert_eq!(state.voice_state_sounds(&voice("2", None, false)), vec![Sound::Leave]);
        assert_eq!(state.voice_state_sounds(&voice("2", Some("other"), false)), vec![Sound::Leave]);
        assert!(state.voice_state_sounds(&voice("3", Some("other"), false)).is_empty());
        assert!(state.voice_state_sounds(&voice("2", Some("vc"), false)).is_empty());
        assert_eq!(state.voice_state_sounds(&voice("2", Some("vc"), true)), vec![Sound::StreamStart]);
    }

    #[test]
    fn call_sounds_wait_for_your_own_join_and_respect_the_toggles() {
        let mut state = in_call();
        state.stream_sounds = false;
        assert!(state.voice_state_sounds(&voice("2", Some("vc"), true)).is_empty());
        state.call_sounds = false;
        assert!(state.voice_state_sounds(&voice("3", Some("vc"), false)).is_empty());
        let mut state = in_call();
        state.voice_joined_at = Some(std::time::Instant::now());
        assert!(state.voice_state_sounds(&voice("3", Some("vc"), false)).is_empty());
        let mut state = in_call();
        state.self_deafened = true;
        assert!(state.voice_state_sounds(&voice("3", Some("vc"), false)).is_empty());
    }

    #[test]
    fn a_stream_ending_plays_only_when_the_streamer_stays() {
        let mut state = in_call();
        state.apply_voice_state(voice("2", Some("vc"), true));
        assert_eq!(state.voice_state_sounds(&voice("2", Some("vc"), false)), vec![Sound::StreamStop]);
        assert_eq!(state.voice_state_sounds(&voice("2", None, false)), vec![Sound::Leave]);
    }

    #[test]
    fn viewers_are_announced_on_your_stream_after_the_first_update() {
        let mut state = in_call();
        let me = state.current_user.as_ref().unwrap().id.clone();
        let key = format!("guild:g:vc:{me}");
        assert!(state.viewer_sounds(&key, &["2".into()]).is_empty());
        state.stream_viewers.insert(key.clone(), vec![]);
        assert_eq!(state.viewer_sounds(&key, &["2".into()]), vec![Sound::ViewerJoin]);
        state.stream_viewers.insert(key.clone(), vec!["2".into()]);
        assert_eq!(state.viewer_sounds(&key, &[]), vec![Sound::ViewerLeave]);
        assert!(state.viewer_sounds("guild:g:vc:9", &["2".into()]).is_empty());
    }

    #[test]
    fn a_muted_dm_is_silent_and_shows_no_unread() {
        let mut state = notifying_state();
        state.apply_guild_settings(vec![settings(serde_json::json!({
            "guild_id": null, "channel_overrides": [{ "channel_id": "dm", "muted": true }]
        }))]);
        assert!(!state.should_notify(&incoming(None, "dm", false), noon()));
        assert!(!state.channel_shows_unread(None, "dm", Some("5")));
        assert!(state.channel_shows_unread(None, "other", Some("5")));
    }

    #[test]
    fn a_muted_guild_shows_no_unread_dot() {
        let mut state = notifying_state();
        state.guild_channels.get_mut("g").unwrap()[0].last_message_id = Some("5".into());
        assert!(state.guild_has_unread("g"));
        state.apply_guild_settings(vec![settings(serde_json::json!({ "guild_id": "g", "muted": true }))]);
        assert!(!state.guild_has_unread("g"));
    }

    #[test]
    fn a_timed_mute_patch_ends_after_the_window_and_a_permanent_one_has_no_end() {
        let timed = mute_patch(true, 3600, noon());
        assert_eq!(timed["mute_config"]["end_time"], "2026-11-08T13:00:00+00:00");
        let forever = mute_patch(true, -1, noon());
        assert!(forever["mute_config"]["end_time"].is_null());
        assert!(mute_patch(false, -1, noon())["mute_config"].is_null());
    }

    fn ranked_role(id: &str, position: i32, managed: bool) -> rustcord_client::models::Role {
        rustcord_client::models::Role { id: id.into(), name: id.into(), permissions: 0, position, color: 0, managed, hoist: false, mentionable: false }
    }

    fn moderator_state(owner: bool) -> AppState {
        let mut state = AppState { current_user: Some(test_user("me", "me", None)), ..Default::default() };
        let mut guild = test_guild("g", "Home");
        guild.owner_id = owner.then(|| "me".to_string());
        state.guilds.push(guild);
        state.guild_roles.insert(
            "g".into(),
            vec![ranked_role("g", 0, false), ranked_role("low", 1, false), ranked_role("bot", 2, true), ranked_role("mod", 3, false), ranked_role("admin", 4, false)],
        );
        state.my_guild_roles.insert("g".into(), vec!["mod".into()]);
        state
    }

    #[test]
    fn only_roles_below_my_top_role_are_assignable() {
        let state = moderator_state(false);
        let ids: Vec<_> = state.assignable_roles("g").iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["low"]);
    }

    #[test]
    fn the_owner_can_assign_every_unmanaged_role() {
        let state = moderator_state(true);
        let ids: Vec<_> = state.assignable_roles("g").iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["admin", "mod", "low"]);
        assert!(state.has_guild_permission("g", rustcord_client::permissions::MANAGE_ROLES));
    }

    #[test]
    fn toggling_a_role_updates_the_member_and_my_roles() {
        let mut state = moderator_state(false);
        state.guild_members.insert("g".into(), vec![test_member("me", "me", None)]);
        state.set_member_role("g", "me", "low", true);
        state.set_member_role("g", "me", "low", true);
        assert_eq!(state.guild_members["g"][0].roles, ["low"]);
        assert_eq!(state.my_guild_roles["g"], ["low"]);
        state.set_member_role("g", "me", "low", false);
        assert!(state.guild_members["g"][0].roles.is_empty());
    }

    #[test]
    fn a_timeout_is_active_only_until_it_expires() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-08T12:00:00+00:00").unwrap().with_timezone(&chrono::Utc);
        assert!(active_timeout(Some("2026-11-08T12:05:00+00:00"), now).is_some());
        assert!(active_timeout(Some("2026-11-08T11:55:00+00:00"), now).is_none());
        assert!(active_timeout(Some("garbage"), now).is_none());
        assert!(active_timeout(None, now).is_none());
    }

    fn test_gif(url: &str) -> rustcord_client::models::Gif {
        serde_json::from_value(serde_json::json!({ "url": url, "src": url })).unwrap()
    }

    #[test]
    fn gif_search_waits_for_typing_to_settle() {
        let start = std::time::Instant::now();
        let mut picker = GifPicker::default();
        assert_eq!(picker.due_query(start).as_deref(), Some(""));
        picker.requested = Some(String::new());
        assert_eq!(picker.due_query(start), None);
        picker.query = "cat ".into();
        picker.edited_at = Some(start);
        assert_eq!(picker.due_query(start + GIF_SEARCH_DEBOUNCE / 2), None);
        assert_eq!(picker.due_query(start + GIF_SEARCH_DEBOUNCE).as_deref(), Some("cat"));
    }

    #[test]
    fn a_stale_gif_result_is_dropped() {
        let mut picker = GifPicker { requested: Some("dog".into()), ..Default::default() };
        assert!(picker.loading());
        assert!(!picker.apply("do".into(), Ok(vec![test_gif("a")])));
        assert!(picker.results.is_empty());
        assert!(picker.apply("dog".into(), Ok(vec![test_gif("b")])));
        assert_eq!(picker.results[0].url, "b");
        assert!(!picker.loading());
    }

    #[test]
    fn a_failed_gif_search_is_not_retried_every_frame() {
        let mut picker = GifPicker { requested: Some("dog".into()), query: "dog".into(), ..Default::default() };
        picker.apply("dog".into(), Err("boom".into()));
        assert_eq!(picker.error.as_deref(), Some("boom"));
        assert_eq!(picker.due_query(std::time::Instant::now()), None);
    }

    fn test_sticker(id: &str, name: &str, available: bool) -> rustcord_client::models::Sticker {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name, "format_type": 1, "available": available })).unwrap()
    }

    fn section_names<'a>(sections: &'a [StickerSection<'a>]) -> Vec<(&'a str, usize)> {
        sections.iter().map(|s| (s.name, s.stickers.len())).collect()
    }

    #[test]
    fn sticker_sections_put_the_open_server_first_then_other_servers_then_packs() {
        let mut state = AppState { selected_guild: Some("g".into()), ..Default::default() };
        state.guilds.push(test_guild("o", "Other"));
        state.guilds.push(test_guild("g", "Home"));
        state.guilds.push(test_guild("e", "Empty"));
        state.guild_stickers.insert("g".into(), vec![test_sticker("1", "cat", true), test_sticker("2", "cat gone", false)]);
        state.guild_stickers.insert("o".into(), vec![test_sticker("4", "dog", true)]);
        state.guild_stickers.insert("e".into(), Vec::new());
        state.sticker_packs = serde_json::from_value(serde_json::json!([
            { "id": "p", "name": "Wumpus", "stickers": [{ "id": "3", "name": "wave", "format_type": 3 }] }
        ]))
        .unwrap();
        let all = state.sticker_sections("");
        assert_eq!(section_names(&all), [("Home", 1), ("Other", 1), ("Wumpus", 1)]);
        assert_eq!(all.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["g", "o", "pack:p"]);
        let cats = state.sticker_sections(" CAT ");
        assert_eq!(section_names(&cats), [("Home", 1)]);
    }

    #[test]
    fn frequently_used_stickers_lead_the_picker_but_not_a_search() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g", "Home"));
        state.guild_stickers.insert("g".into(), vec![test_sticker("1", "cat", true), test_sticker("2", "dog", true)]);
        state.record_sticker_use("2");
        state.record_sticker_use("2");
        state.record_sticker_use("1");
        state.record_sticker_use("gone");
        let all = state.sticker_sections("");
        assert_eq!(all[0].key, FREQUENT_SECTION);
        assert_eq!(all[0].stickers.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["2", "1"]);
        assert!(state.sticker_sections("cat").iter().all(|s| s.key != FREQUENT_SECTION));
    }

    #[test]
    fn usage_ranks_by_count_then_recency_and_stays_bounded() {
        let mut counts = HashMap::new();
        FrequentlyUsed::record(&mut counts, "a", 1);
        FrequentlyUsed::record(&mut counts, "b", 2);
        FrequentlyUsed::record(&mut counts, "a", 3);
        FrequentlyUsed::record(&mut counts, "c", 4);
        assert_eq!(FrequentlyUsed::ranked(&counts), ["a", "c", "b"]);
        for i in 0..FREQUENT_KEEP + 10 {
            FrequentlyUsed::record(&mut counts, &i.to_string(), 10 + i as i64);
        }
        assert_eq!(counts.len(), FREQUENT_KEEP);
        assert!(counts.contains_key("a"));
    }

    #[test]
    fn usage_survives_a_toml_round_trip_with_custom_emoji_keys() {
        let mut used = FrequentlyUsed::default();
        FrequentlyUsed::record(&mut used.emojis, "<a:blob:123>", 5);
        FrequentlyUsed::record(&mut used.emojis, "\u{1F600}", 6);
        let back: FrequentlyUsed = toml::from_str(&toml::to_string(&used).unwrap()).unwrap();
        assert_eq!(back.emojis, used.emojis);
    }

    #[test]
    fn frequent_emojis_drop_custom_ones_you_can_no_longer_use() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g", "Home"));
        state.guild_emojis.insert("g".into(), vec![serde_json::from_value(serde_json::json!({ "id": "7", "name": "blob" })).unwrap()]);
        state.record_emoji_use("<:blob:7>");
        state.record_emoji_use("<:blob:7>");
        state.record_emoji_use("<:gone:8>");
        state.record_emoji_use("\u{1F600}");
        let names: Vec<String> = state
            .frequent_emojis()
            .iter()
            .map(|e| match e {
                FrequentEmoji::Custom(e) => e.name.clone(),
                FrequentEmoji::Unicode(e) => e.as_str().to_string(),
            })
            .collect();
        assert_eq!(names, ["blob", "\u{1F600}"]);
    }

    #[test]
    fn single_select_replaces_and_multiselect_accumulates() {
        let mut view = PollView::default();
        view.toggle(1, false);
        view.toggle(2, false);
        assert_eq!(view.selected, [2]);
        view.toggle(2, false);
        assert!(view.selected.is_empty());
        view.toggle(1, true);
        view.toggle(3, true);
        view.toggle(1, true);
        assert_eq!(view.selected, [3]);
    }

    #[test]
    fn a_poll_draft_needs_a_question_and_one_answer() {
        let mut draft = PollDraft::new("c".into());
        assert!(!draft.can_post());
        draft.question = "lunch?".into();
        assert!(!draft.can_post());
        draft.answers[1] = "pizza".into();
        assert!(draft.can_post());
    }

    #[test]
    fn my_own_vote_event_updates_the_poll_and_clears_my_selection() {
        let mut state = AppState { current_user: Some(test_user("me", "me", None)), ..Default::default() };
        let mut msg = incoming(None, "c", false);
        msg.poll = Some(
            serde_json::from_value(serde_json::json!({
                "question": { "text": "q" },
                "answers": [{ "answer_id": 1, "poll_media": { "text": "a" } }]
            }))
            .unwrap(),
        );
        state.messages.insert("c".into(), vec![std::sync::Arc::new(msg)]);
        state.poll_views.insert("1".into(), PollView { selected: vec![1], show_results: false });
        state.apply_poll_vote("c", "1", "me", 1, true);
        state.apply_poll_vote("c", "1", "other", 1, true);
        let poll = state.messages["c"][0].poll.clone().unwrap();
        assert_eq!((poll.total_votes(), poll.my_votes()), (2, vec![1]));
        assert!(!state.poll_views.contains_key("1"));
    }

    fn bytes_source() -> AttachmentSource {
        AttachmentSource::Bytes { bytes: std::sync::Arc::new(vec![1, 2, 3]), content_type: "image/png".into() }
    }

    #[test]
    fn attachments_queue_per_channel_and_stop_at_the_discord_limit() {
        let mut state = AppState::default();
        for _ in 0..MAX_ATTACHMENTS {
            assert!(state.queue_attachment("a", "image.png".into(), bytes_source()));
        }
        assert!(!state.queue_attachment("a", "one-too-many.png".into(), bytes_source()));
        assert!(state.status_message.is_some());
        assert!(state.queue_attachment_path("b", "/tmp/notes.txt".into()));
        assert_eq!(state.pending_attachments["a"].len(), MAX_ATTACHMENTS);
        assert_eq!(state.pending_attachments["b"][0].filename, "notes.txt");
        assert_eq!(state.take_attachments("a").len(), MAX_ATTACHMENTS);
        assert!(!state.pending_attachments.contains_key("a"));
    }

    #[test]
    fn removing_the_last_attachment_drops_the_channel_entry() {
        let mut state = AppState::default();
        state.queue_attachment("a", "x.png".into(), bytes_source());
        state.queue_attachment("a", "y.png".into(), bytes_source());
        let first = state.pending_attachments["a"][0].id;
        state.remove_attachment("a", first);
        assert_eq!(state.pending_attachments["a"].iter().map(|a| a.filename.as_str()).collect::<Vec<_>>(), ["y.png"]);
        let second = state.pending_attachments["a"][0].id;
        state.remove_attachment("a", second);
        assert!(state.pending_attachments.is_empty());
    }

    #[test]
    fn image_detection_uses_the_content_type_or_the_extension() {
        let mut state = AppState::default();
        state.queue_attachment("a", "clip.bin".into(), bytes_source());
        state.queue_attachment_path("a", "/tmp/Photo.JPG".into());
        state.queue_attachment_path("a", "/tmp/report.pdf".into());
        let flags: Vec<bool> = state.pending_attachments["a"].iter().map(PendingAttachment::is_image).collect();
        assert_eq!(flags, [true, true, false]);
    }

    #[test]
    fn stickers_are_requested_once_for_every_server_missing_them() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut state = AppState { selected_guild: Some("g".into()), ..Default::default() };
        state.guilds.push(test_guild("a", "A"));
        state.guilds.push(test_guild("g", "G"));
        state.guilds.push(test_guild("b", "B"));
        state.guild_stickers.insert("b".into(), Vec::new());
        state.request_stickers(&tx);
        state.request_stickers(&tx);
        let mut sent = Vec::new();
        while let Ok(cmd) = rx.try_recv() {
            sent.push(match cmd {
                crate::backend::UiCommand::LoadGuildStickers { guild_ids } => guild_ids.join(","),
                crate::backend::UiCommand::LoadStickerPacks => "packs".into(),
                _ => "other".into(),
            });
        }
        assert_eq!(sent, ["packs", "g,a"]);
    }

    #[test]
    fn guild_authors_come_from_the_member_list() {
        let mut state = AppState::default();
        state.guild_members.insert("g".into(), vec![test_member("1", "ada", None)]);
        let authors = state.searchable_authors(Some("g"));
        assert!(authors.iter().any(|(id, name)| id == "1" && name == "ada"), "{authors:?}");
    }

    #[test]
    fn a_guild_nickname_wins_over_the_username() {
        let mut state = AppState::default();
        state.guild_members.insert("g".into(), vec![test_member("1", "ada", Some("Countess"))]);
        let authors = state.searchable_authors(Some("g"));
        assert_eq!(authors.iter().find(|(id, _)| id == "1").unwrap().1, "Countess");
    }

    #[test]
    fn an_author_is_never_listed_twice() {
        let mut state = AppState::default();
        state.current_user = Some(test_user("1", "me", None));
        state.guild_members.insert("g".into(), vec![test_member("1", "me", None)]);
        let authors = state.searchable_authors(Some("g"));
        assert_eq!(authors.iter().filter(|(id, _)| id == "1").count(), 1, "{authors:?}");
    }

    #[test]
    fn authors_are_sorted_case_insensitively_by_name() {
        let mut state = AppState::default();
        state.guild_members.insert(
            "g".into(),
            vec![test_member("1", "zoe", None), test_member("2", "Ada", None), test_member("3", "mike", None)],
        );
        let names: Vec<String> = state.searchable_authors(Some("g")).into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["Ada", "mike", "zoe"]);
    }

    #[test]
    fn the_signed_in_user_is_always_offered_as_an_author() {
        let mut state = AppState::default();
        state.current_user = Some(test_user("me", "luna", Some("Luna")));
        let authors = state.searchable_authors(None);
        assert!(authors.iter().any(|(id, name)| id == "me" && name == "Luna"), "{authors:?}");
    }

    #[test]
    fn a_dm_offers_its_recipients() {
        let mut state = AppState::default();
        let mut dm = test_channel("dm", "dm");
        dm.kind = ChannelType::Dm;
        dm.recipients = vec![test_user("2", "friend", None)];
        state.dm_channels.push(dm);
        state.selected_channel = Some("dm".into());
        let authors = state.searchable_authors(None);
        assert!(authors.iter().any(|(id, _)| id == "2"), "{authors:?}");
    }

    #[test]
    fn switching_channels_keeps_each_draft() {
        let mut state = AppState::default();
        state.selected_channel = Some("a".into());
        state.sync_draft_channel();
        state.compose_buf = "half written".into();
        state.selected_channel = Some("b".into());
        state.sync_draft_channel();
        assert_eq!(state.compose_buf, "");
        state.compose_buf = "other".into();
        state.selected_channel = Some("a".into());
        state.sync_draft_channel();
        assert_eq!(state.compose_buf, "half written");
        state.selected_channel = Some("b".into());
        state.sync_draft_channel();
        assert_eq!(state.compose_buf, "other");
    }

    #[test]
    fn switching_away_mid_edit_keeps_the_draft_not_the_edit() {
        let mut state = AppState::default();
        state.selected_channel = Some("a".into());
        state.sync_draft_channel();
        state.compose_buf = "editing text".into();
        state.editing = Some(("m1".into(), "my draft".into()));
        state.selected_channel = Some("b".into());
        state.sync_draft_channel();
        assert!(state.editing.is_none());
        state.selected_channel = Some("a".into());
        state.sync_draft_channel();
        assert_eq!(state.compose_buf, "my draft");
    }

    #[test]
    fn dm_placeholders_use_the_display_name() {
        let mut state = AppState::default();
        let mut dm = test_channel("dm", "dm");
        dm.kind = ChannelType::Dm;
        dm.recipients = vec![test_user("2", "olbiaphleet", Some("lunatest"))];
        state.dm_channels.push(dm);
        state.selected_channel = Some("dm".into());
        state.sync_draft_channel();
        assert_eq!(state.compose_placeholder, "Message @lunatest");
    }

    #[test]
    fn deafening_mutes_and_undeafening_restores_the_previous_mute() {
        let mut state = AppState::default();
        state.toggle_deafen();
        assert!(state.self_deafened && state.self_muted);
        state.toggle_deafen();
        assert!(!state.self_deafened && !state.self_muted);

        state.toggle_mute();
        state.toggle_deafen();
        state.toggle_deafen();
        assert!(state.self_muted && !state.self_deafened);
    }

    #[test]
    fn unmuting_while_deafened_undeafens_too() {
        let mut state = AppState::default();
        state.toggle_deafen();
        state.toggle_mute();
        assert!(!state.self_muted && !state.self_deafened);
    }

    #[test]
    fn mute_state_round_trips_through_settings() {
        let mut state = AppState::default();
        state.toggle_deafen();
        let saved = state.audio_settings();
        assert!(saved.self_mute && saved.self_deaf);
    }

    #[test]
    fn a_remote_mention_count_is_adopted() {
        let mut state = AppState::default();
        state.apply_remote_read_state(&[remote_with_mentions("c", "100", 4)]);
        assert_eq!(state.mention_count("c"), 4);
    }

    #[test]
    fn a_zero_mention_count_clears_a_stale_badge() {
        let mut state = AppState::default();
        state.apply_remote_read_state(&[remote_with_mentions("c", "100", 4)]);
        state.apply_remote_read_state(&[remote_with_mentions("c", "200", 0)]);
        assert_eq!(state.mention_count("c"), 0);
    }

    #[test]
    fn reading_a_channel_clears_its_mention_badge() {
        let mut state = AppState::default();
        state.apply_remote_read_state(&[remote_with_mentions("c", "100", 7)]);
        state.mark_channel_read("c", "200");
        assert_eq!(state.mention_count("c"), 0);
    }

    #[test]
    fn an_unchanged_read_marker_leaves_the_badge_alone() {
        let mut state = AppState::default();
        state.apply_remote_read_state(&[remote_with_mentions("c", "200", 3)]);
        state.mark_channel_read("c", "100");
        assert_eq!(state.mention_count("c"), 3);
    }

    #[test]
    fn seeding_never_overwrites_channels_already_loaded() {
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), Vec::new());
        let seeded = state.seed_guild_channels(vec![("g".into(), vec![test_channel("c", "general")])]);
        assert_eq!(seeded, 0);
        assert!(state.guild_channels["g"].is_empty());
    }

    #[test]
    fn seeding_fills_in_a_guild_never_visited() {
        let mut state = AppState::default();
        let seeded = state.seed_guild_channels(vec![("g".into(), vec![test_channel("c", "general")])]);
        assert_eq!(seeded, 1);
        assert_eq!(state.guild_channels["g"].len(), 1);
    }

    fn test_channel(id: &str, name: &str) -> Channel {
        Channel {
            id: id.into(),
            kind: ChannelType::GuildText,
            guild_id: Some("g".into()),
            name: Some(name.into()),
            topic: None,
            position: Some(0),
            parent_id: None,
            recipients: Vec::new(),
            last_message_id: Some("999".into()),
            icon: None,
            permission_overwrites: Vec::new(),
            thread: Default::default(),
            user_limit: None,
            forum: Default::default(),
            rate_limit_per_user: None,
            is_message_request: false,
            is_spam: false,
        }
    }

    fn remote(channel_id: &str, last_message_id: &str) -> ChannelReadState {
        ChannelReadState { channel_id: channel_id.into(), last_message_id: last_message_id.into(), mention_count: 0 }
    }

    fn guild_channel(id: &str, guild_id: &str, name: &str) -> Channel {
        Channel {
            id: id.into(),
            kind: ChannelType::GuildText,
            guild_id: Some(guild_id.into()),
            name: Some(name.into()),
            topic: None,
            position: Some(0),
            parent_id: None,
            recipients: Vec::new(),
            last_message_id: None,
            icon: None,
            permission_overwrites: Vec::new(),
            thread: Default::default(),
            user_limit: None,
            forum: Default::default(),
            rate_limit_per_user: None,
            is_message_request: false,
            is_spam: false,
        }
    }

    #[test]
    fn creating_a_channel_adds_it_to_its_guild() {
        let mut state = AppState::default();
        state.upsert_channel(guild_channel("c1", "g1", "general"));
        assert_eq!(state.guild_channels["g1"].len(), 1);
    }

    #[test]
    fn updating_a_channel_replaces_it_rather_than_duplicating() {
        let mut state = AppState::default();
        state.upsert_channel(guild_channel("c1", "g1", "general"));
        state.upsert_channel(guild_channel("c1", "g1", "renamed"));
        assert_eq!(state.guild_channels["g1"].len(), 1);
        assert_eq!(state.guild_channels["g1"][0].name.as_deref(), Some("renamed"));
    }

    #[test]
    fn deleting_a_channel_clears_its_selection_and_messages() {
        let mut state = AppState::default();
        state.upsert_channel(guild_channel("c1", "g1", "general"));
        state.messages.insert("c1".into(), Vec::new());
        state.selected_channel = Some("c1".into());
        state.remove_channel("c1", Some("g1"));
        assert!(state.guild_channels["g1"].is_empty());
        assert!(!state.messages.contains_key("c1"));
        assert_eq!(state.selected_channel, None);
    }

    #[test]
    fn deleting_a_channel_leaves_an_unrelated_selection_alone() {
        let mut state = AppState::default();
        state.upsert_channel(guild_channel("c1", "g1", "general"));
        state.upsert_channel(guild_channel("c2", "g1", "other"));
        state.selected_channel = Some("c2".into());
        state.remove_channel("c1", Some("g1"));
        assert_eq!(state.selected_channel.as_deref(), Some("c2"));
    }

    #[test]
    fn leaving_a_guild_drops_its_channels_and_selection() {
        let mut state = AppState::default();
        state.guilds.push(Guild { id: "g1".into(), name: "Guild".into(), icon: None, unavailable: false, owner_id: None });
        state.upsert_channel(guild_channel("c1", "g1", "general"));
        state.selected_guild = Some("g1".into());
        state.selected_channel = Some("c1".into());
        state.remove_guild("g1");
        assert!(state.guilds.is_empty());
        assert!(!state.guild_channels.contains_key("g1"));
        assert_eq!(state.selected_guild, None);
        assert_eq!(state.selected_channel, None);
    }

    #[test]
    fn updating_a_guild_renames_it_in_place() {
        let mut state = AppState::default();
        state.guilds.push(Guild { id: "g1".into(), name: "Old".into(), icon: None, unavailable: false, owner_id: None });
        state.update_guild("g1", Some("New".into()), None);
        assert_eq!(state.guilds[0].name, "New");
    }

    #[test]
    fn updating_an_unknown_guild_is_a_no_op() {
        let mut state = AppState::default();
        state.update_guild("missing", Some("New".into()), None);
        assert!(state.guilds.is_empty());
    }

    #[test]
    fn a_dm_channel_upsert_does_not_need_a_guild() {
        let mut state = AppState::default();
        let mut dm = guild_channel("d1", "ignored", "dm");
        dm.guild_id = None;
        dm.kind = ChannelType::Dm;
        state.upsert_channel(dm);
        assert_eq!(state.dm_channels.len(), 1);
        assert!(state.guild_channels.is_empty());
    }

    #[test]
    fn a_newer_remote_read_advances_local() {
        let mut local = HashMap::from([("c".to_string(), "100".to_string())]);
        assert_eq!(merge_read_state(&mut local, &[remote("c", "200")]), 1);
        assert_eq!(local["c"], "200");
    }

    #[test]
    fn an_older_remote_read_does_not_regress_local() {
        let mut local = HashMap::from([("c".to_string(), "200".to_string())]);
        assert_eq!(merge_read_state(&mut local, &[remote("c", "100")]), 0);
        assert_eq!(local["c"], "200");
    }

    #[test]
    fn an_unknown_channel_is_adopted() {
        let mut local = HashMap::new();
        assert_eq!(merge_read_state(&mut local, &[remote("new", "100")]), 1);
        assert_eq!(local["new"], "100");
    }

    #[test]
    fn snowflakes_compare_numerically_not_lexically() {
        let mut local = HashMap::from([("c".to_string(), "9".to_string())]);
        assert_eq!(merge_read_state(&mut local, &[remote("c", "10")]), 1);
        assert_eq!(local["c"], "10");
    }

    #[test]
    fn merging_is_idempotent() {
        let mut local = HashMap::new();
        let states = [remote("c", "100")];
        assert_eq!(merge_read_state(&mut local, &states), 1);
        assert_eq!(merge_read_state(&mut local, &states), 0);
    }

    fn role(id: &str, name: &str, position: i32, color: u32) -> rustcord_client::models::Role {
        rustcord_client::models::Role { id: id.into(), name: name.into(), permissions: 0, position, color, managed: false, hoist: false, mentionable: false }
    }

    #[test]
    fn the_highest_coloured_role_wins() {
        let mut state = AppState::default();
        state.guild_roles.insert(
            "g".into(),
            vec![role("low", "Member", 1, 0x00FF00), role("high", "Admin", 5, 0xFF0000)],
        );
        let c = state.color_for_roles("g", &["low".into(), "high".into()]).expect("a colour");
        assert_eq!(c[0], 1.0, "expected red from the higher role, got {c:?}");
        assert_eq!(c[1], 0.0);
    }

    #[test]
    fn an_uncoloured_higher_role_does_not_mask_a_coloured_lower_one() {
        let mut state = AppState::default();
        state.guild_roles.insert(
            "g".into(),
            vec![role("low", "Member", 1, 0x00FF00), role("high", "Muted", 9, 0)],
        );
        let c = state.color_for_roles("g", &["low".into(), "high".into()]).expect("a colour");
        assert_eq!(c[1], 1.0, "expected the green lower role, got {c:?}");
    }

    #[test]
    fn a_member_with_no_coloured_roles_has_no_colour() {
        let mut state = AppState::default();
        state.guild_roles.insert("g".into(), vec![role("a", "Default", 0, 0)]);
        assert!(state.color_for_roles("g", &["a".into()]).is_none());
        assert!(state.color_for_roles("g", &[]).is_none());
    }

    #[test]
    fn roles_from_another_guild_are_ignored() {
        let mut state = AppState::default();
        state.guild_roles.insert("g".into(), vec![role("a", "Admin", 3, 0xFF0000)]);
        assert!(state.color_for_roles("other", &["a".into()]).is_none());
        assert!(state.color_for_roles("g", &["unknown".into()]).is_none());
    }

    #[test]
    fn role_colour_decodes_rgb_channels_in_order() {
        assert_eq!(role("a", "a", 0, 0x336699).rgba(), Some([0x33 as f32 / 255.0, 0x66 as f32 / 255.0, 0x99 as f32 / 255.0, 1.0]));
        assert_eq!(role("a", "a", 0, 0).rgba(), None, "colour 0 means inherit, not black");
    }

    #[test]
    fn the_role_name_map_carries_colours() {
        let mut state = AppState::default();
        state.selected_guild = Some("g".into());
        state.guild_roles.insert("g".into(), vec![role("r", "Mods", 2, 0xFF0000), role("p", "Plain", 1, 0)]);
        let map = state.role_name_map();
        assert_eq!(map.get("r").map(|(n, c)| (n.as_str(), c.is_some())), Some(("Mods", true)));
        assert_eq!(map.get("p").map(|(n, c)| (n.as_str(), c.is_some())), Some(("Plain", false)));
    }

    #[test]
    fn the_role_name_map_is_empty_in_a_dm() {
        let mut state = AppState::default();
        state.guild_roles.insert("g".into(), vec![role("r", "Mods", 2, 0xFF0000)]);
        state.selected_guild = None;
        assert!(state.role_name_map().is_empty());
    }

    fn unicode_emoji(name: &str) -> rustcord_client::models::ReactionEmoji {
        rustcord_client::models::ReactionEmoji { id: None, name: Some(name.into()), animated: false }
    }

    fn custom_emoji(name: &str, id: &str) -> rustcord_client::models::ReactionEmoji {
        rustcord_client::models::ReactionEmoji { id: Some(id.into()), name: Some(name.into()), animated: false }
    }

    #[test]
    fn a_first_reaction_creates_the_entry() {
        let mut reactions = Vec::new();
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), false, true);
        assert_eq!(reactions.len(), 1);
        assert_eq!(reactions[0].count, 1);
        assert!(!reactions[0].me);
    }

    #[test]
    fn my_own_reaction_sets_the_me_flag() {
        let mut reactions = Vec::new();
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), true, true);
        assert!(reactions[0].me);
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), false, true);
        assert_eq!(reactions[0].count, 2);
        assert!(reactions[0].me, "another user reacting must not clear my flag");
    }

    #[test]
    fn removing_the_last_reaction_drops_the_entry() {
        let mut reactions = Vec::new();
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), true, true);
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), true, false);
        assert!(reactions.is_empty(), "a zero-count reaction must not linger: {reactions:?}");
    }

    #[test]
    fn removing_one_of_several_keeps_the_entry() {
        let mut reactions = Vec::new();
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), false, true);
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), true, true);
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), true, false);
        assert_eq!(reactions.len(), 1);
        assert_eq!(reactions[0].count, 1);
        assert!(!reactions[0].me, "my flag should clear when I remove mine");
    }

    #[test]
    fn a_remove_for_an_absent_emoji_is_ignored() {
        let mut reactions = Vec::new();
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), true, false);
        assert!(reactions.is_empty());
    }

    #[test]
    fn a_count_never_underflows() {
        let mut reactions = vec![rustcord_client::models::Reaction {
            emoji: unicode_emoji("\u{1F44D}"),
            count: 0,
            me: false,
        }];
        apply_reaction_to(&mut reactions, unicode_emoji("\u{1F44D}"), false, false);
        assert!(reactions.is_empty());
    }

    #[test]
    fn custom_and_unicode_emoji_with_the_same_name_are_distinct() {
        let mut reactions = Vec::new();
        apply_reaction_to(&mut reactions, unicode_emoji("smile"), false, true);
        apply_reaction_to(&mut reactions, custom_emoji("smile", "123"), false, true);
        assert_eq!(reactions.len(), 2, "id must participate in identity: {reactions:?}");
    }

    #[test]
    fn the_rest_path_for_a_custom_emoji_includes_its_id() {
        assert_eq!(custom_emoji("smile", "123").reaction_path(), "smile:123");
        assert_eq!(unicode_emoji("\u{1F44D}").reaction_path(), "\u{1F44D}");
    }

    fn test_guild(id: &str, name: &str) -> rustcord_client::models::Guild {
        rustcord_client::models::Guild { id: id.into(), name: name.into(), icon: None, unavailable: false, owner_id: None }
    }

    #[test]
    fn switcher_entries_cover_guilds_channels_and_dms() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g1", "My Server"));
        state.guild_channels.insert("g1".into(), vec![guild_channel("c1", "g1", "general")]);
        state.dm_channels.push(Channel {
            id: "d1".into(),
            kind: ChannelType::Dm,
            guild_id: None,
            name: None,
            topic: None,
            position: None,
            parent_id: None,
            recipients: vec![rustcord_client::models::User {
                id: "u1".into(),
                username: "friend".into(),
                global_name: None,
                discriminator: "0".into(),
                avatar: None,
                bot: false,
                primary_guild: None,
            }],
            last_message_id: None,
            icon: None,
            permission_overwrites: Vec::new(),
            thread: Default::default(),
            user_limit: None,
            forum: Default::default(),
            rate_limit_per_user: None,
            is_message_request: false,
            is_spam: false,
        });

        let entries = state.switcher_entries();
        let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
        assert!(labels.contains(&"My Server"), "{labels:?}");
        assert!(labels.contains(&"#general"), "{labels:?}");
        assert!(labels.contains(&"friend"), "{labels:?}");
    }

    #[test]
    fn forward_targets_list_dms_then_text_channels_and_filter_by_guild_name() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g1", "My Server"));
        let mut voice = guild_channel("v1", "g1", "lounge");
        voice.kind = ChannelType::GuildVoice;
        state.guild_channels.insert("g1".into(), vec![guild_channel("c1", "g1", "general"), voice]);
        let mut dm = guild_channel("d1", "", "");
        dm.kind = ChannelType::Dm;
        dm.guild_id = None;
        dm.recipients = vec![test_user("u1", "friend", None)];
        state.dm_channels.push(dm);

        let labels: Vec<String> = state.forward_targets("").into_iter().map(|t| t.label).collect();
        assert_eq!(labels, ["friend", "#general"]);
        let by_guild = state.forward_targets("my serv");
        assert_eq!(by_guild.len(), 1);
        assert_eq!(by_guild[0].detail.as_deref(), Some("My Server"));
        assert!(state.forward_targets("nobody").is_empty());
    }

    #[test]
    fn a_forward_dialog_caps_its_targets_and_toggles_off() {
        let mut dialog = ForwardDialog::for_message(&incoming(Some("g"), "c", false));
        assert_eq!(dialog.source.kind, rustcord_client::models::MESSAGE_REFERENCE_FORWARD);
        assert_eq!((dialog.source.message_id.as_deref(), dialog.source.guild_id.as_deref()), (Some("1"), Some("g")));
        assert_eq!(dialog.preview, "hi");
        for id in ["a", "b", "c", "d", "e", "f"] {
            dialog.toggle(id);
        }
        assert_eq!(dialog.selected, ["a", "b", "c", "d", "e"]);
        dialog.toggle("b");
        assert_eq!(dialog.selected, ["a", "c", "d", "e"]);
    }

    #[test]
    fn forward_previews_describe_messages_without_text() {
        assert_eq!(forward_preview("", 0, true), "Voice message");
        assert_eq!(forward_preview("", 2, false), "2 attachments");
        assert_eq!(forward_preview("", 1, false), "1 attachment");
        assert_eq!(forward_preview("", 0, false), "Message");
        assert!(forward_preview(&"x".repeat(200), 0, false).ends_with("..."));
    }

    #[test]
    fn a_failed_clip_load_clears_the_pending_play() {
        let mut state = AppState::default();
        state.voice_play_pending = Some("u".into());
        state.on_voice_clip_loaded("u".into(), Err("404".into()));
        assert!(state.voice_play_pending.is_none());
        assert!(matches!(state.voice_clips.get("u"), Some(VoiceClip::Failed(e)) if e == "404"));
        assert!(!state.voice_audio_active());
    }

    #[test]
    fn a_clip_that_loads_without_being_asked_for_is_only_cached() {
        let mut state = AppState::default();
        state.on_voice_clip_loaded("u".into(), Ok(std::sync::Arc::new(vec![0; 480])));
        assert!(state.voice_player.is_none());
        assert!(matches!(state.voice_clips.get("u"), Some(VoiceClip::Ready(s)) if s.len() == 480));
    }

    #[test]
    fn playing_an_unloaded_clip_requests_it_once() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut state = AppState::default();
        state.toggle_voice_clip("u", &tx);
        state.toggle_voice_clip("u", &tx);
        assert!(matches!(rx.try_recv(), Ok(crate::backend::UiCommand::LoadVoiceClip { url }) if url == "u"));
        assert!(rx.try_recv().is_err());
        assert_eq!(state.voice_play_pending.as_deref(), Some("u"));
        assert!(state.voice_audio_active());
    }

    #[test]
    fn switcher_skips_voice_and_category_channels() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g1", "S"));
        let mut voice = guild_channel("v1", "g1", "Lobby");
        voice.kind = ChannelType::GuildVoice;
        let mut category = guild_channel("cat1", "g1", "TEXT");
        category.kind = ChannelType::GuildCategory;
        state.guild_channels.insert("g1".into(), vec![voice, category, guild_channel("c1", "g1", "general")]);

        let labels: Vec<String> = state.switcher_entries().into_iter().map(|e| e.label).collect();
        assert!(labels.contains(&"#general".to_string()), "{labels:?}");
        assert!(!labels.iter().any(|l| l.contains("Lobby")), "voice channel leaked: {labels:?}");
        assert!(!labels.iter().any(|l| l.contains("TEXT")), "category leaked: {labels:?}");
    }

    #[test]
    fn a_channel_entry_carries_its_guild_for_switching() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g1", "S"));
        state.guild_channels.insert("g1".into(), vec![guild_channel("c1", "g1", "general")]);
        let entry = state.switcher_entries().into_iter().find(|e| e.label == "#general").expect("the channel");
        assert_eq!(
            entry.target,
            crate::switcher::Target::Channel { guild_id: "g1".into(), channel_id: "c1".into() },
            "a channel in another guild must switch guild too"
        );
    }

    #[test]
    fn a_guild_with_no_loaded_channels_still_appears() {
        let mut state = AppState::default();
        state.guilds.push(test_guild("g1", "Unloaded"));
        let labels: Vec<String> = state.switcher_entries().into_iter().map(|e| e.label).collect();
        assert_eq!(labels, vec!["Unloaded".to_string()]);
    }
}

fn snowflake_order(a: &str, b: &str) -> std::cmp::Ordering {
    snowflake_value(a).cmp(&snowflake_value(b))
}

#[cfg(test)]
mod thread_tests {
    use super::*;

    fn thread(id: &str, parent: &str, joined: bool, archived: bool) -> Channel {
        let mut value = serde_json::json!({
            "id": id, "type": 11, "guild_id": "g", "parent_id": parent, "name": id,
            "thread_metadata": { "archived": archived }
        });
        if joined {
            value["member"] = serde_json::json!({ "flags": 1 });
        }
        serde_json::from_value(value).unwrap()
    }

    fn text(id: &str) -> Channel {
        serde_json::from_value(serde_json::json!({ "id": id, "type": 0, "guild_id": "g", "name": id })).unwrap()
    }

    fn message(content: &str) -> Message {
        serde_json::from_value(serde_json::json!({
            "id": "m", "channel_id": "c", "content": content, "timestamp": "2026-11-08T12:00:00+00:00", "edited_timestamp": null,
            "author": { "id": "u", "username": "u", "discriminator": "0" }
        }))
        .unwrap()
    }

    #[test]
    fn reloading_a_guilds_channels_keeps_its_threads() {
        let mut state = AppState::default();
        state.replace_guild_channels("g".into(), vec![text("c"), thread("t", "c", true, false)]);
        state.replace_guild_channels("g".into(), vec![text("c")]);
        assert!(state.find_guild_channel("t").is_some());
    }

    #[test]
    fn a_thread_update_without_membership_keeps_the_accounts_membership() {
        let mut state = AppState::default();
        state.upsert_channel(thread("t", "c", true, false));
        state.upsert_channel(thread("t", "c", false, false));
        assert!(state.find_guild_channel("t").unwrap().is_joined_thread());
    }

    #[test]
    fn a_list_sync_replaces_only_the_named_channels_threads_and_keeps_the_open_one() {
        let mut state = AppState::default();
        state.replace_guild_channels("g".into(), vec![text("a"), text("b"), thread("ta", "a", true, false), thread("tb", "b", true, false), thread("open", "a", false, false)]);
        state.selected_channel = Some("open".into());
        state.sync_threads("g", Some(&["a".to_string()]), vec![thread("ta2", "a", true, false)]);
        let ids: Vec<&str> = state.guild_channels["g"].iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&"tb") && ids.contains(&"ta2") && ids.contains(&"open"));
        assert!(!ids.contains(&"ta"));
    }

    #[test]
    fn the_sidebar_lists_joined_active_threads_and_the_open_one() {
        let mut state = AppState::default();
        state.replace_guild_channels("g".into(), vec![
            text("c"),
            thread("1001", "c", true, false),
            thread("1002", "c", true, true),
            thread("1003", "c", false, false),
            thread("1004", "c", true, false),
        ]);
        state.selected_channel = Some("1003".into());
        let ids: Vec<&str> = state.sidebar_threads("g", "c").iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["1004", "1003", "1001"]);
    }

    #[test]
    fn joining_and_leaving_follow_thread_members_updates() {
        let mut state = AppState::default();
        state.current_user = Some(serde_json::from_value(serde_json::json!({ "id": "me", "username": "me", "discriminator": "0" })).unwrap());
        state.upsert_channel(thread("t", "c", false, false));
        state.apply_thread_members_update("t", Some(3), &["me".into()], &[]);
        assert!(state.find_guild_channel("t").unwrap().is_joined_thread());
        assert_eq!(state.find_guild_channel("t").unwrap().thread.member_count, Some(3));
        state.apply_thread_members_update("t", None, &[], &["me".into()]);
        assert!(!state.find_guild_channel("t").unwrap().is_joined_thread());
    }

    #[test]
    fn the_browser_splits_joined_active_and_archived_threads() {
        let mut state = AppState::default();
        state.replace_guild_channels("g".into(), vec![text("c"), thread("10", "c", true, false), thread("11", "c", false, false), thread("12", "c", true, true)]);
        state.thread_browser = Some(ThreadBrowser::new("c".into()));
        state.apply_archived_threads("c", 0, rustcord_client::rest::ThreadSearchPage {
            threads: vec![thread("12", "c", true, true), thread("13", "c", false, true), thread("10", "c", true, false)],
            has_more: true,
            indexing: false,
            first_messages: Vec::new(),
        });
        let lists = state.thread_browser_lists("g", "c");
        let ids = |list: &[Channel]| list.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&lists.joined), ["10"]);
        assert_eq!(ids(&lists.active), ["11"]);
        assert_eq!(ids(&lists.archived), ["13", "12"]);
        assert!(state.thread_browser.as_ref().unwrap().has_more);
    }

    #[test]
    fn a_later_archived_page_appends_without_duplicates() {
        let mut state = AppState::default();
        state.thread_browser = Some(ThreadBrowser::new("c".into()));
        let page = |ids: &[&str]| rustcord_client::rest::ThreadSearchPage { threads: ids.iter().map(|id| thread(id, "c", false, true)).collect(), has_more: false, indexing: false, first_messages: Vec::new() };
        state.apply_archived_threads("c", 0, page(&["1", "2"]));
        state.apply_archived_threads("c", 25, page(&["2", "3"]));
        state.apply_archived_threads("other", 0, page(&["9"]));
        let ids: Vec<&str> = state.thread_browser.as_ref().unwrap().archived.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["1", "2", "3"]);
    }

    #[test]
    fn a_joined_thread_without_read_state_counts_as_read_up_to_joining() {
        let mut state = AppState::default();
        let mut joined = thread("t", "c", true, false);
        joined.thread.member.as_mut().unwrap().join_timestamp = Some("2026-11-08T12:00:00+00:00".into());
        state.upsert_channel(joined);
        let at_join = ((chrono::DateTime::parse_from_rfc3339("2026-11-08T12:00:00+00:00").unwrap().timestamp_millis() - DISCORD_EPOCH_MS) as u64) << 22;
        assert!(!state.channel_is_unread("t", Some(&(at_join - 1).to_string())));
        assert!(state.channel_is_unread("t", Some(&(at_join + (1 << 22)).to_string())));
        assert!(state.channel_is_unread("other", Some("5")));
    }

    #[test]
    fn voice_capacity_counts_occupants_and_blocks_a_full_channel() {
        let mut state = AppState::default();
        let voice: Channel = serde_json::from_value(serde_json::json!({ "id": "v", "type": 2, "guild_id": "g", "name": "talk", "user_limit": 2 })).unwrap();
        let open: Channel = serde_json::from_value(serde_json::json!({ "id": "o", "type": 2, "guild_id": "g", "name": "open", "user_limit": 0 })).unwrap();
        let in_voice = |user: &str| -> rustcord_client::models::VoiceState {
            serde_json::from_value(serde_json::json!({ "guild_id": "g", "channel_id": "v", "user_id": user, "session_id": "s" })).unwrap()
        };
        state.voice_channel_states.insert("g".into(), vec![in_voice("a")]);
        assert_eq!(state.voice_occupancy("g", &voice), Some((1, 2)));
        assert_eq!(state.voice_occupancy("g", &open), None);
        assert!(!state.voice_channel_blocks_join("g", &voice));
        state.voice_channel_states.get_mut("g").unwrap().push(in_voice("b"));
        state.current_user = Some(serde_json::from_value(serde_json::json!({ "id": "me", "username": "me", "discriminator": "0" })).unwrap());
        state.guild_roles.insert("g".into(), Vec::new());
        state.guilds.push(serde_json::from_value(serde_json::json!({ "id": "g", "name": "G", "icon": null, "owner_id": "someone" })).unwrap());
        assert!(state.voice_channel_blocks_join("g", &voice));
        state.guilds[0].owner_id = Some("me".into());
        assert!(!state.voice_channel_blocks_join("g", &voice), "owners can always join");
    }

    #[test]
    fn an_interaction_waits_then_succeeds_fails_or_times_out() {
        let mut state = AppState::default();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.start_interaction("n1".into(), Some("m".into()), serde_json::json!({}), &tx);
        assert!(matches!(rx.try_recv(), Ok(crate::backend::UiCommand::SendInteraction { .. })));
        assert!(state.message_awaits_interaction("m"));
        state.finish_interaction("n1", None);
        assert!(!state.message_awaits_interaction("m") && state.interaction_errors.is_empty());
        state.start_interaction("n2".into(), Some("m".into()), serde_json::json!({}), &tx);
        state.finish_interaction("n2", Some("This interaction failed".into()));
        assert_eq!(state.interaction_errors.get("m").map(String::as_str), Some("This interaction failed"));
        state.start_interaction("n3".into(), Some("m".into()), serde_json::json!({}), &tx);
        assert!(state.interaction_errors.is_empty(), "a new click clears the old failure");
        state.expire_interactions(std::time::Instant::now() + INTERACTION_TIMEOUT);
        assert_eq!(state.interaction_errors.get("m").map(String::as_str), Some("The application did not respond"));
    }

    #[test]
    fn a_form_closes_on_success_and_keeps_its_answers_on_failure() {
        let modal = rustcord_client::interactions::Modal::parse(&serde_json::json!({
            "id": "i", "nonce": "click", "custom_id": "f", "title": "T", "application": { "id": "app" },
            "components": [ { "type": 1, "components": [ { "type": 4, "custom_id": "x", "label": "X" } ] } ]
        }))
        .unwrap();
        let mut state = AppState::default();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        state.start_interaction("click".into(), Some("m".into()), serde_json::json!({}), &tx);
        state.open_modal(modal);
        assert!(!state.message_awaits_interaction("m"), "a form ends the click's wait");
        let form = state.modal_form.as_mut().unwrap();
        form.answers.insert("x".into(), rustcord_client::interactions::ModalAnswer::Text("hi".into()));
        form.sending = Some("submit".into());
        state.pending_interactions.insert("submit".into(), PendingInteraction { message_id: None, started: std::time::Instant::now() });
        state.finish_interaction("submit", Some("This interaction failed".into()));
        let form = state.modal_form.as_ref().expect("still open");
        assert_eq!(form.error.as_deref(), Some("This interaction failed"));
        assert!(form.answers.contains_key("x"));
        state.modal_form.as_mut().unwrap().sending = Some("again".into());
        state.finish_interaction("again", None);
        assert!(state.modal_form.is_none());
    }

    fn command_index(names: &[&str]) -> rustcord_client::commands::CommandIndex {
        let commands: Vec<serde_json::Value> = names
            .iter()
            .enumerate()
            .map(|(i, name)| serde_json::json!({ "id": i.to_string(), "application_id": "app", "version": "1", "type": 1, "name": name, "description": "", "options": [ { "type": 4, "name": "count", "description": "", "required": true, "min_value": 1 } ] }))
            .collect();
        rustcord_client::commands::CommandIndex::from_response(&serde_json::json!({ "applications": [], "application_commands": commands })).unwrap()
    }

    #[test]
    fn command_indexes_load_once_and_refresh_when_stale() {
        use rustcord_client::rest::CommandScope;
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), vec![text("c")]);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.request_command_indexes("c", &tx);
        state.request_command_indexes("c", &tx);
        let mut sent = Vec::new();
        while let Ok(command) = rx.try_recv() {
            if let crate::backend::UiCommand::LoadCommandIndex { scope } = command {
                sent.push(scope);
            }
        }
        assert_eq!(sent, [CommandScope::Guild("g".into()), CommandScope::User]);
        assert!(state.commands_for_channel("c").1, "still loading");
        state.apply_command_index(CommandScope::Guild("g".into()), Some(command_index(&["roll"])));
        state.apply_command_index(CommandScope::User, Some(command_index(&[])));
        let (index, loading) = state.commands_for_channel("c");
        assert!(!loading && index.commands.len() == 1);
        state.request_command_indexes("c", &tx);
        assert!(rx.try_recv().is_err(), "a fresh index isn't fetched again");
        state.mark_command_indexes_stale(Some("g"));
        state.request_command_indexes("c", &tx);
        assert!(matches!(rx.try_recv(), Ok(crate::backend::UiCommand::LoadCommandIndex { scope: CommandScope::Guild(_) })));
        assert!(rx.try_recv().is_err(), "the account's own index wasn't touched");
        assert_eq!(state.commands_for_channel("c").0.commands.len(), 1, "a stale index still shows while it refreshes");
    }

    #[test]
    fn an_active_command_checks_its_options_then_sends_and_waits() {
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), vec![text("c")]);
        let index = command_index(&["roll"]);
        let entry = rustcord_client::commands::chat_entries(&index.commands, true).remove(0);
        state.active_command = Some(ActiveCommand::new("c".into(), entry, None));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.submit_active_command(&tx);
        assert_eq!(state.active_command.as_ref().unwrap().error.as_deref(), Some("count is required"));
        state.active_command.as_mut().unwrap().values[0] = "0".into();
        state.submit_active_command(&tx);
        assert!(state.active_command.as_ref().unwrap().error.as_deref().unwrap().contains("at least"));
        state.active_command.as_mut().unwrap().values[0] = "3".into();
        state.submit_active_command(&tx);
        assert!(state.active_command.is_none());
        let Ok(crate::backend::UiCommand::SendInteraction { nonce, body }) = rx.try_recv() else { panic!("not sent") };
        assert_eq!(body["data"]["options"][0]["value"], 3);
        assert_eq!(body["guild_id"], "g");
        assert_eq!(state.pending_commands.len(), 1);
        state.finish_interaction(&nonce, Some("This interaction failed".into()));
        assert_eq!(state.pending_commands[0].error.as_deref(), Some("This interaction failed"));
        state.pending_commands.clear();
    }

    fn forum() -> Channel {
        serde_json::from_value(serde_json::json!({ "id": "f", "type": 15, "guild_id": "g", "name": "ideas", "last_message_id": "300" })).unwrap()
    }

    fn post(id: &str, last: &str, pinned: bool) -> Channel {
        serde_json::from_value(serde_json::json!({
            "id": id, "type": 11, "guild_id": "g", "parent_id": "f", "name": format!("post {id}"), "last_message_id": last,
            "flags": if pinned { 2 } else { 0 }, "thread_metadata": { "archived": false }
        }))
        .unwrap()
    }

    #[test]
    fn opening_a_forum_asks_for_older_posts_not_messages() {
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), vec![forum()]);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.open_channel("f", &tx);
        let mut sent = Vec::new();
        while let Ok(command) = rx.try_recv() {
            sent.push(command);
        }
        assert!(sent.iter().any(|c| matches!(c, crate::backend::UiCommand::LoadArchivedThreads { channel_id, .. } if channel_id == "f")));
        assert!(!sent.iter().any(|c| matches!(c, crate::backend::UiCommand::SelectChannel { .. })));
        assert!(state.forum_view.is_some());
    }

    #[test]
    fn switching_back_to_a_guild_reopens_its_last_channel() {
        let text = |id: &str, guild: &str| -> Channel { serde_json::from_value(serde_json::json!({ "id": id, "type": 0, "guild_id": guild, "name": id })).unwrap() };
        let mut state = AppState::default();
        state.guild_channels.insert("g1".into(), vec![text("a", "g1"), text("b", "g1")]);
        state.guild_channels.insert("g2".into(), vec![text("c", "g2")]);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        state.select_guild("g1".into(), &tx);
        assert_eq!(state.selected_channel, None);
        state.open_channel("b", &tx);
        state.select_guild("g2".into(), &tx);
        state.open_channel("c", &tx);
        state.select_guild("g1".into(), &tx);
        assert_eq!(state.selected_channel.as_deref(), Some("b"));
        state.guild_channels.get_mut("g2").unwrap().clear();
        state.select_guild("g2".into(), &tx);
        assert_eq!(state.selected_channel, None);
    }

    #[test]
    fn dm_home_reopens_the_last_dm() {
        let dm: Channel = serde_json::from_value(serde_json::json!({ "id": "dm", "type": 1, "recipients": [] })).unwrap();
        let mut state = AppState::default();
        state.dm_channels.push(dm);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        state.open_dm_home(&tx);
        assert_eq!(state.selected_channel, None);
        state.open_dm("dm", &tx);
        state.select_guild("g".into(), &tx);
        state.open_dm_home(&tx);
        assert_eq!((state.selected_guild.as_deref(), state.selected_channel.as_deref()), (None, Some("dm")));
        state.dm_channels.clear();
        state.open_dm_home(&tx);
        assert_eq!(state.selected_channel, None);
    }

    #[test]
    fn forum_posts_list_pinned_first_then_by_activity_and_filter_by_search() {
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), vec![forum(), post("101", "150", false), post("102", "250", false), post("103", "120", true)]);
        state.forum_view = Some(ForumView::new("f".into()));
        let (active, _) = state.forum_posts("f");
        let ids: Vec<&str> = active.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["103", "102", "101"]);
        state.forum_view.as_mut().unwrap().search = "101".into();
        assert_eq!(state.forum_posts("f").0.len(), 1);
    }

    #[test]
    fn first_messages_are_fetched_in_batches_once() {
        let mut state = AppState::default();
        let mut channels = vec![forum()];
        channels.extend((0..23).map(|i| post(&format!("{}", 200 + i), &format!("{}", 400 + i), false)));
        state.guild_channels.insert("g".into(), channels);
        state.forum_view = Some(ForumView::new("f".into()));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.request_forum_post_data("f", &tx);
        let mut batches = Vec::new();
        while let Ok(crate::backend::UiCommand::LoadForumPostData { thread_ids, .. }) = rx.try_recv() {
            batches.push(thread_ids.len());
        }
        assert_eq!(batches, [10, 10, 3]);
        state.request_forum_post_data("f", &tx);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_new_post_needs_a_title_a_message_and_a_required_tag() {
        let mut forum = forum();
        forum.forum.flags = rustcord_client::models::CHANNEL_FLAG_REQUIRE_TAG;
        let mut draft = NewPost::default();
        assert_eq!(draft.validate(&forum), Err("Your post needs a title"));
        draft.title = "Idea".into();
        assert_eq!(draft.validate(&forum), Err("Your post needs a message"));
        draft.body = "Details".into();
        assert_eq!(draft.validate(&forum), Err("This forum requires a tag"));
        draft.tags.push("1".into());
        assert_eq!(draft.validate(&forum), Ok(()));
    }

    #[test]
    fn opening_channels_subscribes_each_member_list_once() {
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), vec![text("c"), thread("t", "c", true, false), forum()]);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let subscriptions = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<crate::backend::UiCommand>| {
            let mut out = Vec::new();
            while let Ok(command) = rx.try_recv() {
                if let crate::backend::UiCommand::SubscribeMemberList { channel_id, .. } = command {
                    out.push(channel_id);
                }
            }
            out
        };
        state.open_channel("c", &tx);
        state.open_channel("t", &tx);
        state.open_channel("f", &tx);
        assert_eq!(subscriptions(&mut rx), ["c"], "a thread shares its channel's list and a forum has none");
        state.resubscribe_member_list(&tx);
        assert!(subscriptions(&mut rx).is_empty(), "the forum is open, so nothing to resubscribe");
    }

    #[test]
    fn a_member_list_update_fills_members_presences_and_rows() {
        let mut state = AppState::default();
        state.guild_channels.insert("g".into(), vec![text("c")]);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        state.open_channel("c", &tx);
        let update = rustcord_client::member_list::MemberListUpdate::parse(&serde_json::json!({
            "guild_id": "g", "id": "everyone", "groups": [ { "id": "online", "count": 1 } ],
            "ops": [ { "op": "SYNC", "range": [0, 99], "items": [
                { "group": { "id": "online", "count": 1 } },
                { "member": { "user": { "id": "u", "username": "ann", "discriminator": "0" }, "roles": [], "joined_at": "2026-01-01T00:00:00+00:00", "nick": "Annie", "presence": { "status": "dnd", "activities": [] } } }
            ] } ]
        }))
        .unwrap();
        state.apply_member_list_update(update);
        assert_eq!(state.member_lists["g"].rows.len(), 2);
        assert!(state.guild_members["g"].iter().any(|m| m.nick.as_deref() == Some("Annie")));
        assert_eq!(state.presence_for("u"), rustcord_client::models::PresenceStatus::Dnd);
    }

    fn chat_message(id: &str) -> Message {
        serde_json::from_value(serde_json::json!({
            "id": id, "channel_id": "c", "content": "x", "timestamp": "2026-11-08T12:00:00+00:00", "edited_timestamp": null,
            "author": { "id": "a", "username": "a", "discriminator": "0" }
        }))
        .unwrap()
    }

    #[test]
    fn marking_unread_moves_the_marker_before_the_message_and_holds_it() {
        let mut state = AppState::default();
        state.set_message_history("c".into(), vec![chat_message("100"), chat_message("200"), chat_message("300")]);
        state.mark_channel_read("c", "300");
        assert_eq!(state.mark_unread_from("c", "200"), "100");
        assert!(state.channel_is_unread("c", Some("300")));
        assert!(!state.auto_read_allowed("c"));
        assert_eq!(state.mark_unread_from("c", "100"), "99", "the first loaded message falls back to the snowflake before it");
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        state.open_channel("c", &tx);
        assert!(state.auto_read_allowed("c"));
    }

    #[test]
    fn slowmode_starts_after_sending_unless_exempt() {
        let mut state = AppState::default();
        let mut slow = text("c");
        slow.rate_limit_per_user = Some(10);
        state.guild_channels.insert("g".into(), vec![slow]);
        state.current_user = Some(serde_json::from_value(serde_json::json!({ "id": "me", "username": "me", "discriminator": "0" })).unwrap());
        state.guild_roles.insert("g".into(), Vec::new());
        state.guilds.push(serde_json::from_value(serde_json::json!({ "id": "g", "name": "G", "icon": null, "owner_id": "someone" })).unwrap());
        state.manual_unread.insert("c".into());
        state.note_message_sent("c");
        let now = std::time::Instant::now();
        assert_eq!(state.slowmode_remaining("c", now), Some(10));
        assert_eq!(state.slowmode_remaining("c", now + std::time::Duration::from_millis(9_200)), Some(1));
        assert_eq!(state.slowmode_remaining("c", now + std::time::Duration::from_secs(11)), None);
        assert!(state.auto_read_allowed("c"), "sending ends a manual unread");
        state.slowmode_until.clear();
        state.guilds[0].owner_id = Some("me".into());
        state.note_message_sent("c");
        assert!(state.slowmode_until.is_empty(), "the owner is exempt");
    }

    #[test]
    fn the_composer_is_blocked_without_send_permission_or_in_a_locked_thread() {
        let mut state = AppState::default();
        let mut locked = thread("t", "c", true, false);
        locked.thread.thread_metadata.as_mut().unwrap().locked = true;
        state.guild_channels.insert("g".into(), vec![text("c"), locked]);
        state.current_user = Some(serde_json::from_value(serde_json::json!({ "id": "me", "username": "me", "discriminator": "0" })).unwrap());
        state.guilds.push(serde_json::from_value(serde_json::json!({ "id": "g", "name": "G", "icon": null, "owner_id": "someone" })).unwrap());
        assert_eq!(state.composer_block("c"), None, "unknown roles never block");
        state.guild_roles.insert("g".into(), vec![serde_json::from_value(serde_json::json!({ "id": "g", "name": "@everyone", "permissions": "0", "position": 0, "color": 0 })).unwrap()]);
        assert!(state.composer_block("c").unwrap().contains("permission"));
        assert_eq!(state.composer_block("t"), Some("This thread is locked."));
        state.guilds[0].owner_id = Some("me".into());
        assert_eq!(state.composer_block("c"), None);
        assert_eq!(state.composer_block("t"), None);
    }

    #[test]
    fn unread_dms_are_listed_newest_first_and_skip_muted_ones() {
        let mut state = AppState::default();
        let dm = |id: &str, last: &str| -> Channel {
            serde_json::from_value(serde_json::json!({ "id": id, "type": 1, "last_message_id": last, "recipients": [ { "id": format!("u{id}"), "username": "x", "discriminator": "0" } ] })).unwrap()
        };
        state.dm_channels = vec![dm("1", "100"), dm("2", "300"), dm("3", "200")];
        state.mention_counts.insert("1".into(), 1);
        state.mention_counts.insert("2".into(), 4);
        let ids: Vec<&str> = state.unread_dms().iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["2", "1"]);
    }

    #[test]
    fn the_qr_login_draws_a_code_names_the_scanner_and_hands_over_the_token() {
        use rustcord_client::remote_auth::{Outcome, Step};
        let mut qr = QrLogin::Waiting;
        qr.apply(Step::Code("https://discord.com/ra/abcdef".into()));
        let QrLogin::Code { modules, width } = &qr else { panic!("no code") };
        assert_eq!(modules.len(), width * width);
        assert!(modules.iter().any(|dark| *dark) && modules.iter().any(|dark| !dark));
        qr.apply(Step::Scanned { name: "luna".into(), avatar_url: None });
        assert!(matches!(&qr, QrLogin::Scanned { name, .. } if name == "luna"));
        assert_eq!(qr.finish(Outcome::Token("tok".into())).as_deref(), Some("tok"));
        assert!(matches!(qr, QrLogin::Finishing));
        assert_eq!(qr.finish(Outcome::Expired), None);
        assert!(matches!(&qr, QrLogin::Ended(reason) if reason.contains("expired")));
    }

    fn rail_guild(id: &str) -> Guild {
        serde_json::from_value(serde_json::json!({ "id": id, "name": format!("Server {id}"), "icon": null })).unwrap()
    }

    #[test]
    fn discords_rail_replaces_the_local_one_and_keeps_folders_open() {
        use rustcord_client::user_settings::{Folder, RailEntry};
        let mut state = AppState::default();
        state.guilds = vec![rail_guild("1"), rail_guild("2"), rail_guild("3"), rail_guild("9")];
        let layout = vec![
            RailEntry::Guild("3".into()),
            RailEntry::Folder(Folder { id: 5, name: None, color: Some(0xff0000), guild_ids: vec!["1".into(), "2".into()] }),
        ];
        state.apply_discord_rail(layout.clone());
        state.rail_folders[0].expanded = true;
        state.apply_discord_rail(layout);
        assert!(state.rail_folders[0].expanded, "expanded stays this client's own");
        assert_eq!(state.rail_folders[0].color, [1.0, 0.0, 0.0, 1.0]);
        assert!(!state.rail_sync_pending, "applying Discord's rail never echoes it back");
        let order: Vec<String> = state
            .rail_order
            .iter()
            .map(|item| match item {
                RailItem::Guild(id) => id.clone(),
                RailItem::Folder(index) => format!("folder{index}"),
            })
            .collect();
        assert_eq!(order, ["9", "3", "folder0"], "a server Discord's list doesn't place goes on top");
        assert_eq!(state.folder_label(&state.rail_folders[0]), "Server 1, Server 2");
    }

    #[test]
    fn a_local_change_is_marked_for_discord_and_encodes_back() {
        use rustcord_client::user_settings::RailEntry;
        let mut state = AppState::default();
        state.guilds = vec![rail_guild("1"), rail_guild("2"), rail_guild("3")];
        state.apply_discord_rail(vec![RailEntry::Guild("1".into()), RailEntry::Guild("2".into()), RailEntry::Guild("3".into())]);
        state.create_folder_from_guilds("3", "1");
        assert!(state.rail_sync_pending);
        let entries = state.rail_entries();
        assert!(matches!(&entries[0], RailEntry::Folder(f) if f.guild_ids == ["1", "3"] && f.name.is_none() && f.id > 0));
        assert!(matches!(&entries[1], RailEntry::Guild(id) if id == "2"));
        let round_trip = rustcord_client::user_settings::server_rail(&rustcord_client::user_settings::encode_server_rail(&entries)).unwrap();
        assert_eq!(round_trip, entries);
    }

    #[test]
    fn settings_arriving_before_the_server_list_are_kept_whole() {
        use rustcord_client::user_settings::RailEntry;
        let mut state = AppState::default();
        state.apply_discord_rail(vec![RailEntry::Guild("1".into()), RailEntry::Guild("2".into())]);
        assert_eq!(state.rail_order.len(), 2);
    }

    #[test]
    fn default_thread_names_follow_the_messages_first_line() {
        assert_eq!(default_thread_name(&message("## Release plans\nmore")), "Release plans");
        assert_eq!(default_thread_name(&message("   ")), "Thread");
        let long = default_thread_name(&message("this sentence is definitely going to be much longer than forty characters"));
        assert_eq!(long, "this sentence is definitely going to be...");
    }

    #[test]
    fn the_thread_form_requires_a_name_and_a_starter_without_a_message() {
        let mut form = ThreadForm::new(&text("c"), None);
        assert_eq!(form.validate(), Err("Thread Name is required"));
        form.name = "Plans".into();
        assert_eq!(form.validate(), Err("Starter Message is required"));
        form.starter = "hello".into();
        assert_eq!(form.validate(), Ok(("Plans".into(), Some("hello".into()))));
        form.private = true;
        assert_eq!(form.thread_kind(), ChannelType::GuildPrivateThread);
        let from_message = ThreadForm::new(&text("c"), Some(&message("hey all")));
        assert_eq!(from_message.validate(), Ok(("hey all".into(), None)));
        assert!(!from_message.allows_private());
    }
}

