use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserActivity {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityTag {
    pub server_id: String,
    #[serde(default)]
    pub server_name: String,
    pub tag: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityTagPreview {
    #[serde(default, alias = "id")]
    pub server_id: String,
    #[serde(default, alias = "name")]
    pub server_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default, alias = "communityTag")]
    pub tag: Option<String>,
    #[serde(default, alias = "communityTagIcon")]
    pub icon: Option<String>,
    #[serde(default, alias = "communityTagColor")]
    pub color: Option<u32>,
    #[serde(default)]
    pub member_count: Option<u64>,
    #[serde(default, alias = "alreadyMember")]
    pub is_member: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default = "default_offline")]
    pub status: String,
    #[serde(default)]
    pub devices: Vec<String>,
    #[serde(default)]
    pub activities: Vec<UserActivity>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub accent_color: Option<u32>,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub name_color_end: Option<u32>,
    #[serde(default)]
    pub profile_css: Option<String>,
    #[serde(default)]
    pub pronouns: Option<String>,
    #[serde(default)]
    pub badges: Vec<String>,
    #[serde(default)]
    pub community_tag: Option<CommunityTag>,
    #[serde(default)]
    pub bot: Option<bool>,
    #[serde(default)]
    pub created_at: String,
}

fn default_offline() -> String {
    "offline".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfUser {
    #[serde(flatten)]
    pub user: User,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub dm_privacy: Option<String>,
    #[serde(default)]
    pub friend_request_privacy: Option<String>,
    #[serde(default)]
    pub typing_indicators: Option<bool>,
    #[serde(default)]
    pub typing_text: Option<String>,
    #[serde(default)]
    pub e2ee_strict: Option<bool>,
    #[serde(default)]
    pub game_activity: Option<bool>,
    #[serde(default)]
    pub two_factor_enabled: Option<bool>,
    #[serde(default)]
    pub has_password: Option<bool>,
    #[serde(default)]
    pub lockdown: Option<bool>,
    #[serde(default)]
    pub community_tag_server_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthTokens {
    pub access_token: String,
    pub expires_in: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResult {
    pub user: SelfUser,
    pub tokens: AuthTokens,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginChallenge {
    #[serde(default)]
    pub email2fa_required: Option<bool>,
    #[serde(default)]
    pub login_token: Option<String>,
    #[serde(default)]
    pub passkey_required: Option<bool>,
    #[serde(default)]
    pub ceremony_token: Option<String>,
    #[serde(default)]
    pub user: Option<SelfUser>,
    #[serde(default)]
    pub tokens: Option<AuthTokens>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub default_message_notifications: Option<String>,
    #[serde(default)]
    pub vanity_code: Option<String>,
    #[serde(default)]
    pub community_tag: Option<String>,
    #[serde(default)]
    pub community_tag_icon: Option<String>,
    #[serde(default)]
    pub community_tag_color: Option<u32>,
    #[serde(default)]
    pub owner_id: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub background_url: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub parent_category_id: Option<String>,
    #[serde(default)]
    pub nsfw: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub server_id: String,
    pub name: String,
    #[serde(default)]
    pub color: u32,
    #[serde(default)]
    pub permissions: String,
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub hoist: bool,
    #[serde(default)]
    pub mentionable: bool,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelOverwrite {
    pub id: String,
    pub channel_id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub target_id: String,
    #[serde(default)]
    pub allow: String,
    #[serde(default)]
    pub deny: String,
}

pub const ROLE_ICON_PRESETS: &[(&str, &str)] = &[
    ("crown", "👑"),
    ("shield", "🛡"),
    ("star", "★"),
    ("sword", "⚔"),
    ("flame", "🔥"),
    ("bolt", "⚡"),
    ("gem", "◆"),
    ("heart", "♥"),
    ("rocket", "🚀"),
    ("moon", "☾"),
    ("leaf", "♣"),
    ("skull", "☠"),
    ("gamepad", "🎮"),
    ("cat", "🐱"),
    ("sparkles", "✦"),
    ("wrench", "🔧"),
];

pub fn role_icon_glyph(icon: &str) -> Option<String> {
    let trimmed = icon.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key = trimmed.to_ascii_lowercase();
    let mapped = match key.as_str() {
        "crown" | "owner" => Some("👑"),
        "shield" | "mod" | "admin" => Some("🛡"),
        "star" | "verified" => Some("★"),
        "sword" => Some("⚔"),
        "flame" | "fire" => Some("🔥"),
        "bolt" | "zap" => Some("⚡"),
        "gem" | "diamond" => Some("◆"),
        "heart" => Some("♥"),
        "rocket" => Some("🚀"),
        "moon" => Some("☾"),
        "leaf" => Some("♣"),
        "skull" => Some("☠"),
        "drop" => Some("💧"),
        "mushroom" => Some("🍄"),
        "cat" => Some("🐱"),
        "gamepad" => Some("🎮"),
        "sparkles" => Some("✦"),
        "wrench" | "staff" => Some("🔧"),
        "trophy" => Some("🏆"),
        "music" => Some("♪"),
        "code" => Some("</>") ,
        "lock" => Some("🔒"),
        "key" => Some("🔑"),
        _ => None,
    };
    Some(mapped.map(str::to_string).unwrap_or_else(|| trimmed.to_string()))
}

pub fn community_tag_icon_glyph(icon: &str) -> &'static str {
    match icon.trim().to_ascii_lowercase().as_str() {
        "leaf" => "♣",
        "sword" => "⚔",
        "heart" => "♥",
        "flame" => "🔥",
        "drop" => "💧",
        "skull" => "☠",
        "moon" => "☾",
        "bolt" => "⚡",
        "star" => "★",
        "mushroom" => "🍄",
        "crown" => "👑",
        "shield" => "🛡",
        "gem" => "◆",
        "cat" => "🐱",
        "gamepad" => "🎮",
        "rocket" => "🚀",
        _ => "★",
    }
}

pub const PERMISSION_DEFS: &[(u64, &str, &str)] = &[
    (1 << 0, "Administrator", "Full access to all server settings and channels"),
    (1 << 1, "Manage Server", "Edit server details and community settings"),
    (1 << 2, "Manage Roles", "Create, edit, and assign lower roles"),
    (1 << 3, "Manage Channels", "Create, edit, and delete channels"),
    (1 << 4, "Manage Invites", "Create and revoke server invites"),
    (1 << 5, "Kick Members", "Remove members from the server"),
    (1 << 6, "Ban Members", "Permanently ban members"),
    (1 << 7, "Manage Nicknames", "Change nicknames of other members"),
    (1 << 8, "Manage Messages", "Delete or pin messages from others"),
    (1 << 9, "View Channels", "Read and view server channels"),
    (1 << 10, "Send Messages", "Post messages in text channels"),
    (1 << 11, "Embed Links", "Display link previews in messages"),
    (1 << 12, "Attach Files", "Upload images and files"),
    (1 << 13, "Add Reactions", "React to messages with emojis"),
    (1 << 14, "Mention Everyone", "Notify everyone in a channel"),
    (1 << 15, "Read History", "View previous channel messages"),
    (1 << 16, "Connect", "Join voice channels"),
    (1 << 17, "Speak", "Talk in voice channels"),
    (1 << 18, "Video", "Share camera in voice channels"),
    (1 << 19, "Screen Share", "Stream screen in voice channels"),
    (1 << 20, "Mute Members", "Server-mute members in voice"),
    (1 << 21, "Deafen Members", "Server-deafen members in voice"),
    (1 << 22, "Move Members", "Move members between voice channels"),
    (1 << 23, "Timeout Members", "Temporarily mute members"),
    (1 << 24, "View Audit Log", "Inspect server moderation history"),
    (1 << 25, "Manage Expressions", "Manage custom emojis and sounds"),
    (1 << 26, "Manage Events", "Create and edit scheduled events"),
];

pub fn parse_permissions(raw: &str) -> u64 {
    raw.trim().parse::<u64>().unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMember {
    pub id: String,
    pub server_id: String,
    pub user_id: String,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub role_ids: Vec<String>,
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDetail {
    pub server: Server,
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(default)]
    pub members: Vec<ServerMember>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub content_type: String,
    pub size: u64,
    #[serde(default)]
    pub thumbhash: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reaction {
    pub emoji: String,
    pub count: u32,
    #[serde(default)]
    pub me: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    pub author: User,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub edited_at: Option<String>,
    #[serde(default)]
    pub reply_to_id: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub ciphertext: Option<String>,
    #[serde(default)]
    pub enc_epoch: Option<i32>,
    #[serde(default)]
    pub enc_version: Option<i32>,
    #[serde(default)]
    pub system_notice: Option<String>,
}

impl Message {
    pub fn is_encrypted(&self) -> bool {
        self.ciphertext.as_deref().is_some_and(|c| !c.is_empty())
            || self.enc_version.is_some()
            || self.enc_epoch.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub background_url: Option<String>,
    #[serde(default)]
    pub participants: Vec<User>,
    #[serde(default)]
    pub last_message_at: Option<String>,
    #[serde(default)]
    pub latest_message: Option<Message>,
}

impl Conversation {
    pub fn display_title(&self, self_user_id: &str) -> String {
        if let Some(name) = self.name.as_deref().filter(|s| !s.trim().is_empty()) {
            return name.to_string();
        }
        let others: Vec<&str> = self
            .participants
            .iter()
            .filter(|u| u.id != self_user_id)
            .map(|u| {
                if u.display_name.is_empty() {
                    u.username.as_str()
                } else {
                    u.display_name.as_str()
                }
            })
            .collect();
        if others.is_empty() {
            "Direct Message".to_string()
        } else {
            others.join(", ")
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub id: String,
    pub user: User,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequest {
    pub id: String,
    pub user: User,
    pub direction: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequests {
    #[serde(default)]
    pub incoming: Vec<FriendRequest>,
    #[serde(default)]
    pub outgoing: Vec<FriendRequest>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dm_privacy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub friend_request_privacy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typing_indicators: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typing_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_activity: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreadEntry {
    pub channel_id: String,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub unread: bool,
    #[serde(default)]
    pub unread_count: u32,
    #[serde(default)]
    pub mention_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub server_id: String,
    #[serde(default)]
    pub inviter_id: String,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub max_uses: Option<i32>,
    #[serde(default)]
    pub uses: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthProviderInfo {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub configured: bool,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopOAuthStart {
    pub state: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopOAuthPoll {
    pub status: String,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub user: Option<SelfUser>,
    #[serde(default)]
    pub oauth2fa: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileApprovalStart {
    pub approval_id: String,
    pub poll_token: String,
    pub code: String,
    #[serde(default)]
    pub expires_in: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileApprovalStatus {
    pub status: String,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub user: Option<SelfUser>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstaDownloadResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub converted: bool,
    #[serde(default)]
    pub clean_url: Option<String>,
    #[serde(default)]
    pub attachment: Option<Attachment>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerBan {
    pub user: User,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub banned_by_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEmoji {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub animated: bool,
    #[serde(default)]
    pub creator_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    pub id: String,
    pub action: String,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub target_type: Option<String>,
    #[serde(default)]
    pub changes: serde_json::Value,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub actor: Option<User>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotpStatus {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub backup_codes_remaining: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotpSetup {
    pub secret: String,
    pub otpauth_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotpEnableResult {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub backup_codes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSession {
    pub id: String,
    #[serde(default)]
    pub current: bool,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeDevice {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub platform: String,
    pub ik_sig_pub: String,
    pub ik_dh_pub: String,
    pub bundle_sig: String,
    #[serde(default)]
    pub authorized_by: Option<String>,
    #[serde(default)]
    pub authorization_sig: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub last_seen_at: String,
    #[serde(default)]
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeLogEntry {
    pub seq: i32,
    pub kind: String,
    pub payload: String,
    pub entry_hash: String,
    #[serde(default)]
    pub prev_hash: Option<String>,
    pub signature: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeLogHead {
    pub seq: i32,
    pub entry_hash: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeDeviceList {
    pub user_id: String,
    #[serde(default)]
    pub devices: Vec<E2eeDevice>,
    #[serde(default)]
    pub log: Vec<E2eeLogEntry>,
    #[serde(default)]
    pub head: Option<E2eeLogHead>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeChannelState {
    pub channel_id: String,
    pub channel_type: String,
    #[serde(default)]
    pub e2ee: bool,
    #[serde(default)]
    pub epoch_number: i32,
    #[serde(default)]
    pub capable: bool,
    #[serde(default)]
    pub rotation_required: bool,
    #[serde(default)]
    pub current_epoch_created_at: Option<String>,
    #[serde(default)]
    pub current_epoch_message_count: i64,
    #[serde(default)]
    pub member_devices: Vec<E2eeDevice>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEpoch {
    pub id: String,
    pub channel_id: String,
    pub epoch: i32,
    pub created_by: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeKeyEnvelope {
    pub epoch_id: String,
    pub device_id: String,
    pub ephemeral_pub: String,
    pub wrap_nonce: String,
    pub wrapped: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEpochKey {
    pub epoch: E2eeEpoch,
    pub envelope: E2eeKeyEnvelope,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEpochKeysResponse {
    #[serde(default)]
    pub keys: Vec<E2eeEpochKey>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeTransferStart {
    pub transfer_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeTransferBlobResponse {
    pub blob: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeTransferBlobPutResponse {
    #[serde(default)]
    pub expires_in: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeTransferGrant {
    pub grant: String,
    pub transfer_id: String,
    #[serde(default)]
    pub expires_in: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEmailCodeResponse {
    pub login_token: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeKeyDeletionStatus {
    #[serde(default)]
    pub pending: bool,
    #[serde(default)]
    pub requested_at: Option<String>,
    #[serde(default)]
    pub execute_after: Option<String>,
    #[serde(default)]
    pub erased: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeLogEntryInput {
    pub payload: String,
    pub prev_hash: Option<String>,
    pub entry_hash: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEnrollGenesisBody {
    pub name: String,
    pub platform: String,
    pub ik_sig_pub: String,
    pub ik_dh_pub: String,
    pub bundle_sig: String,
    pub identity_generation: String,
    pub log: E2eeLogEntryInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeAddDeviceBody {
    pub name: String,
    pub platform: String,
    pub ik_sig_pub: String,
    pub ik_dh_pub: String,
    pub bundle_sig: String,
    pub transfer_id: String,
    pub grant: String,
    pub authorized_by: String,
    pub authorization_sig: String,
    pub log: E2eeLogEntryInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeRevokeDeviceBody {
    pub device_id: String,
    pub signer_device_id: String,
    pub revoked_at: String,
    pub log: E2eeLogEntryInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEnvelopeInput {
    pub device_id: String,
    pub ephemeral_pub: String,
    pub wrap_nonce: String,
    pub wrapped: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeMintEpochBody {
    pub id: String,
    pub created_by: String,
    pub envelopes: Vec<E2eeEnvelopeInput>,
    #[serde(default)]
    pub announce: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeTransferGrantBody {
    pub transfer_id: String,
    pub ik_sig_pub: String,
    pub ik_dh_pub: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub login_token: Option<String>,
}

fn default_sound_volume() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSound {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default = "default_sound_volume")]
    pub volume: f32,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub creator_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

impl ServerSound {
    pub fn normalize(mut self) -> Self {
        if self.duration_ms == 0 && self.duration > 0.0 {
            self.duration_ms = (self.duration * 1000.0).round() as u64;
        } else if self.duration == 0.0 && self.duration_ms > 0 {
            self.duration = (self.duration_ms as f64) / 1000.0;
        }
        self
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionItem {
    pub id: String,
    pub provider: String,
    #[serde(alias = "name")]
    pub account_name: String,
    #[serde(default, alias = "profileUrl")]
    pub account_url: Option<String>,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionProvider {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceState {
    pub channel_id: String,
    pub user_id: String,
    #[serde(default = "default_true")]
    pub joined: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub deafened: bool,
    #[serde(default)]
    pub video: bool,
    #[serde(default)]
    pub screen_sharing: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceJoinResponse {
    pub token: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrE2eeTransfer {
    pub transfer_id: String,
    pub grant: String,
    pub authorized_by: String,
    pub authorization_sig: String,
    pub log: E2eeLogEntryInput,
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub ephemeral_pub: Option<String>,
    #[serde(default)]
    pub approver_ik_dh_pub: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrStartResponse {
    pub token: String,
    #[serde(default)]
    pub expires_in: Option<i64>,
    #[serde(default)]
    pub transfer_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPollResponse {
    pub status: String,
    #[serde(default)]
    pub session: Option<AuthResult>,
    #[serde(default)]
    pub e2ee_transfer: Option<QrE2eeTransfer>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub preview_url: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleCreateInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hoist: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mentionable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleUpdateInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hoist: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mentionable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerUpdateInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner_url: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_message_notifications: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vanity_code: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub user: User,
    #[serde(default)]
    pub relation: String,
    #[serde(default)]
    pub blocking: bool,
    #[serde(default)]
    pub blocked_by: bool,
    #[serde(default)]
    pub mutual_friends: Vec<User>,
    #[serde(default)]
    pub mutual_servers: Vec<Server>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_encrypted_messages() {
        let mut msg = Message {
            id: "m1".into(),
            channel_id: "c1".into(),
            author: User::default(),
            content: "hello".into(),
            created_at: String::new(),
            edited_at: None,
            reply_to_id: None,
            attachments: vec![],
            reactions: vec![],
            pinned: false,
            ciphertext: None,
            enc_epoch: None,
            enc_version: None,
            system_notice: None,
        };
        assert!(!msg.is_encrypted());

        msg.ciphertext = Some("base64blob".into());
        msg.content.clear();
        assert!(msg.is_encrypted());
    }

    #[test]
    fn dm_display_title_skips_self() {
        let conv = Conversation {
            icon_url: None, background_url: None,
            id: "dm1".into(),
            kind: "dm".into(),
            name: None,
            participants: vec![
                User {
                    id: "me".into(),
                    username: "me".into(),
                    display_name: "Me".into(),
                    ..Default::default()
                },
                User {
                    id: "other".into(),
                    username: "alice".into(),
                    display_name: "Alice".into(),
                    ..Default::default()
                },
            ],
            last_message_at: None,
            latest_message: None,
        };
        assert_eq!(conv.display_title("me"), "Alice");
    }

    #[test]
    fn deserializes_role_icon_and_user_community_tag() {
        let role: Role = serde_json::from_str(
            r#"{"id":"r1","serverId":"s1","name":"Admin","icon":"crown","permissions":"1"}"#,
        )
        .unwrap();
        assert_eq!(role.icon.as_deref(), Some("crown"));
        assert_eq!(role_icon_glyph("crown").as_deref(), Some("👑"));

        let role_no_icon: Role = serde_json::from_str(
            r#"{"id":"r2","serverId":"s1","name":"Member"}"#,
        )
        .unwrap();
        assert_eq!(role_no_icon.icon, None);

        let user: User = serde_json::from_str(
            r#"{"id":"u1","username":"ada","displayName":"Ada","communityTag":{"serverId":"s1","serverName":"Oranges","tag":"ORNG","icon":"star","color":16742936}}"#,
        )
        .unwrap();
        let tag = user.community_tag.unwrap();
        assert_eq!(tag.server_id, "s1");
        assert_eq!(tag.tag, "ORNG");
        assert_eq!(community_tag_icon_glyph(&tag.icon), "★");
    }
}