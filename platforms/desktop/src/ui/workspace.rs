mod calls;
mod expressions;
mod groups;
mod menus;
mod picker;
mod server_settings;
use expressions::Expressions;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use gpui::{
    div, hsla, img, prelude::*, px, rgb, ClipboardItem, Context, Entity, EventEmitter,
    FocusHandle, Focusable, Image, ImageFormat, KeyDownEvent, MouseButton, RenderImage,
    Rgba, ScrollHandle, Window,
};
use serde_json::json;

use crate::api::{
    parse_permissions, ApiClient, AuditLogEntry, Channel, ChannelOverwrite, CommunityTag,
    CommunityTagPreview, Conversation, Friend, FriendRequests, GifItem, Invite, Message, Reaction,
    SelfUser, Server, ServerBan, ServerDetail, ServerEmoji, ServerSound, UnreadEntry, User,
    PERMISSION_DEFS,
};
use crate::config::AppConfig;
use crate::e2ee::{CodeLinkOutcome, DecryptedMessage, E2eeManager, E2eeStatus};
use crate::media::{AudioPlayer, CallEngine, VoiceRecorder};
use crate::platform;
use crate::platform::game_presence::{DetectedGame, GameRegistry};
use crate::platform::media_presence::MediaTrack;
use crate::realtime::{ReactionEventPayload, RealtimeClient, RealtimeEvent};
use crate::theme::Theme;
use crate::ui::assets;
use crate::ui::orang_calc::evaluate_orang_calc;
use crate::ui::text_input::{TextInput, TextInputEvent};

const QUICK_REACT_EMOJIS: &[&str] = &[
    "\u{1F44D}",
    "\u{2764}\u{FE0F}",
    "\u{1F602}",
    "\u{1F525}",
    "\u{1F389}",
];
const TYPING_SEND_INTERVAL: Duration = Duration::from_secs(3);
const TYPING_EXPIRE_AFTER: Duration = Duration::from_secs(5);
const ORANGMOVE_THRESHOLD_BYTES: u64 = 8 * 1024 * 1024;
const ORANGCALC_LEARN_URL: &str = "https://github.com/Orang-Studio/OrangCalc/tree/linux";
const INSTADOWNLOAD_LEARN_URL: &str = "https://github.com/Orang-Studio/InstaDownload";
const ORANGMOVE_URL: &str = "https://move.oranges.lt/";
const ORANGMATE_URL: &str = "https://mate.oranges.lt/";

const ALL_ROLE_ICONS: &[&str] = &[
    "crown",
    "shield",
    "sword",
    "star",
    "flame",
    "bolt",
    "gem",
    "heart",
    "code",
    "wrench",
    "megaphone",
    "music",
    "gamepad",
    "skull",
    "rocket",
    "leaf",
    "eye",
    "lock",
    "sparkles",
    "trophy",
];

const COMMUNITY_TAG_ICON_LIST: &[(&str, &str)] = &[
    ("leaf", "Leaf"),
    ("sword", "Sword"),
    ("heart", "Heart"),
    ("flame", "Flame"),
    ("drop", "Drop"),
    ("skull", "Skull"),
    ("moon", "Moon"),
    ("bolt", "Bolt"),
    ("star", "Star"),
    ("mushroom", "Mushroom"),
    ("crown", "Crown"),
    ("shield", "Shield"),
    ("gem", "Gem"),
    ("cat", "Cat"),
    ("gamepad", "Gamepad"),
    ("rocket", "Rocket"),
];

const COMMUNITY_TAG_COLOR_SWATCHES: &[u32] = &[
    0x4ade80, 0x34d399, 0x22d3ee, 0x38bdf8, 0x818cf8, 0xa78bfa, 0xf472b6, 0xfb7185, 0xef4444,
    0xff7a18, 0xfacc15, 0xe5e7eb,
];

fn normalize_role_icon_id(icon: &str) -> Option<String> {
    let trimmed = icon.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let mapped = match trimmed.as_str() {
        "owner" => "crown",
        "mod" | "admin" => "shield",
        "verified" => "star",
        "fire" => "flame",
        "zap" => "bolt",
        "diamond" => "gem",
        "staff" => "wrench",
        other => other,
    };
    Some(mapped.to_string())
}

fn is_image_attachment(content_type: &str, filename: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    if ct.starts_with("image/") && !ct.contains("svg") {
        return true;
    }
    let lower = filename.to_ascii_lowercase();
    lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
        || lower.ends_with(".gif")
}

fn guess_image_format(content_type: &str, url: &str, bytes: &[u8]) -> ImageFormat {
    let ct = content_type.to_ascii_lowercase();
    if ct.contains("image/png") {
        return ImageFormat::Png;
    } else if ct.contains("image/webp") {
        return ImageFormat::Webp;
    } else if ct.contains("image/gif") {
        return ImageFormat::Gif;
    } else if ct.contains("image/jpeg") || ct.contains("image/jpg") {
        return ImageFormat::Jpeg;
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return ImageFormat::Png;
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return ImageFormat::Webp;
    } else if bytes.starts_with(b"GIF8") {
        return ImageFormat::Gif;
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return ImageFormat::Jpeg;
    }
    let path_only = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    if path_only.ends_with(".png") {
        ImageFormat::Png
    } else if path_only.ends_with(".webp") {
        ImageFormat::Webp
    } else if path_only.ends_with(".gif") {
        ImageFormat::Gif
    } else {
        ImageFormat::Jpeg
    }
}

fn extract_instagram_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let clean = token.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';'));
        let lower = clean.to_ascii_lowercase();
        let rest = if let Some(r) = lower.strip_prefix("https://") {
            r
        } else if let Some(r) = lower.strip_prefix("http://") {
            r
        } else {
            lower.as_str()
        };
        let host_rest = rest.strip_prefix("www.").unwrap_or(rest);
        if let Some(path) = host_rest.strip_prefix("instagram.com/") {
            if path.starts_with("reel/")
                || path.starts_with("reels/")
                || path.starts_with("p/")
                || path.starts_with("tv/")
            {
                let suffix = path.split('/').nth(1).unwrap_or("");
                if !suffix.is_empty() {
                    if clean.starts_with("http://") || clean.starts_with("https://") {
                        return Some(clean.to_string());
                    }
                    return Some(format!("https://{clean}"));
                }
            }
        }
    }
    None
}

fn is_valid_fen(text: &str) -> bool {
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            for win in parts.windows(4) {
                let board = win[0];
                let side = win[1];
                let castle = win[2];
                let ep = win[3];
                if board.matches('/').count() == 7
                    && board.chars().all(|c| {
                        matches!(
                            c,
                            '/' | '1'..='8' | 'p' | 'n' | 'b' | 'r' | 'q' | 'k' | 'P' | 'N' | 'B' | 'R' | 'Q' | 'K'
                        )
                    })
                    && (side == "w" || side == "b")
                    && !castle.is_empty()
                    && castle.chars().all(|c| matches!(c, '-' | 'K' | 'Q' | 'k' | 'q'))
                    && (ep == "-" || ep.len() == 2)
                {
                    return true;
                }
            }
        }
    }
    false
}

fn detect_chess_game(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("chess.com/game/") || lower.contains("lichess.org/") {
        for tok in trimmed.split_whitespace() {
            let l = tok.to_ascii_lowercase();
            if l.contains("chess.com/game/") || l.contains("lichess.org/") {
                return Some(tok.chars().take(68).collect());
            }
        }
    }
    if trimmed.contains("[Event \"") || (trimmed.contains("[White \"") && trimmed.contains("[Black \"")) {
        let line = trimmed.lines().next().unwrap_or(trimmed);
        return Some(line.chars().take(68).collect());
    }
    if is_valid_fen(trimmed) {
        let line = trimmed.lines().find(|l| l.matches('/').count() >= 7).unwrap_or(trimmed);
        return Some(format!("FEN: {}", line.chars().take(60).collect::<String>()));
    }
    if let Some(pos) = trimmed.find("1.") {
        let after = trimmed[pos + 2..].trim_start();
        let mut iter = after.split_whitespace();
        if let (Some(m1), Some(m2)) = (iter.next(), iter.next()) {
            let is_move = |m: &str| {
                let c0 = m.chars().next().unwrap_or(' ');
                let has_rank = m.chars().any(|c| ('1'..='8').contains(&c));
                let has_file = m.chars().any(|c| ('a'..='h').contains(&c));
                (matches!(c0, 'a'..='h' | 'K' | 'Q' | 'R' | 'B' | 'N') && has_rank && has_file)
                    || m.starts_with("O-O")
            };
            if is_move(m1) && is_move(m2) {
                return Some(trimmed[pos..].chars().take(68).collect());
            }
        }
    }
    None
}

fn format_bytes(size: u64) -> String {
    if size >= 1024 * 1024 * 1024 {
        format!("{:.2} GiB", size as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if size >= 1024 * 1024 {
        format!("{:.1} MiB", size as f64 / (1024.0 * 1024.0))
    } else if size >= 1024 {
        format!("{:.1} KiB", size as f64 / 1024.0)
    } else {
        format!("{size} B")
    }
}

fn extract_profile_effect_from_css(css: &str) -> String {
    let lower = css.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(start) = rest.find("/*") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("*/") else {
            break;
        };
        let inner = after[..end].trim();
        if let Some(val) = inner.strip_prefix("oc-effect") {
            if let Some(id_raw) = val.trim_start().strip_prefix(':') {
                let id = id_raw.trim();
                if matches!(
                    id,
                    "embers" | "sakura" | "neon-rain" | "aurora" | "matrix" | "starfield" | "glitch"
                ) {
                    return id.to_string();
                }
            }
        }
        rest = &after[end + 2..];
    }
    "none".to_string()
}

fn profile_effect_meta(effect: &str) -> Option<(&'static str, &'static str, &'static str, u32)> {
    match effect {
        "embers" => Some(("Ember Glow", "flame", "EMBER", 0xff6a1a)),
        "sakura" => Some(("Sakura", "sparkles", "SAKURA", 0xf472b6)),
        "neon-rain" => Some(("Neon Rain", "zap", "NEON", 0x22d3ee)),
        "aurora" => Some(("Aurora", "sun", "AURORA", 0x34d399)),
        "matrix" => Some(("Matrix Rain", "terminal", "MATRIX", 0x22c55e)),
        "starfield" => Some(("Starfield", "star", "STARS", 0x93c5fd)),
        "glitch" => Some(("Glitch", "cpu", "GLITCH", 0xe879f9)),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct PendingAttachment {
    id: Option<String>,
    filename: String,
    size: u64,
    #[allow(dead_code)]
    url: Option<String>,
    expires_at: Option<String>,
    is_orangmove: bool,
}

#[derive(Debug, Clone)]
struct ProfilePopoverState {
    user: User,
    server_id: Option<String>,
    is_self: bool,
    effect: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FriendsTab {
    All,
    Online,
    Pending,
    Add,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServerSettingsTab {
    Overview,
    Notifications,
    CommunityTag,
    Roles,
    Invites,
    Bans,
    Emojis,
    Sounds,
    AuditLog,
}

#[derive(Debug, Clone)]
pub enum WorkspaceEvent {
    OpenSettings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NavSection {
    Home,
    Server(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MainPane {
    Friends,
    Channel { id: String, is_dm: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AddServerTab {
    Create,
    Join,
}

#[derive(Clone)]
enum WorkspaceModal {
    AddServer {
        tab: AddServerTab,
    },
    CreateChannel {
        server_id: String,
        kind: String,
        parent_category_id: Option<String>,
    },
    EditChannel {
        server_id: String,
        channel_id: String,
    },
    QuickSwitcher,
    CreateInvite {
        server_id: String,
        invite_url: Option<String>,
        copied: bool,
    },
    CommunityTag {
        tag: CommunityTag,
        preview: Option<CommunityTagPreview>,
        loading: bool,
        joining: bool,
    },
    RoleSettings {
        server_id: String,
        selected_role_id: String,
        draft_permissions: u64,
        draft_icon: Option<String>,
        saved_notice: Option<String>,
    },
    ChannelPermissions {
        server_id: String,
        channel_id: String,
        channel_name: String,
        selected_role_id: String,
        overwrites: Vec<ChannelOverwrite>,
        draft_allow: u64,
        draft_deny: u64,
        loading: bool,
        saved_notice: Option<String>,
    },
    ServerSettings {
        server_id: String,
        tab: ServerSettingsTab,
        vanity_code: Option<String>,
        tag_icon: String,
        tag_color: u32,
        selected_role_id: String,
        draft_permissions: u64,
        draft_icon: Option<String>,
        draft_role_color: u32,
        draft_role_hoist: bool,
        draft_role_mentionable: bool,
        invites: Vec<Invite>,
        bans: Vec<ServerBan>,
        expressions: Option<Entity<Expressions>>,
        permissions: u64,
        audit_logs: Vec<AuditLogEntry>,
        audit_filter: String,
        audit_offset: u32,
        audit_has_more: bool,
        tab_loading: bool,
        saved_notice: Option<String>,
    },
    LinkDevice {
        sas: Option<String>,
        status_text: Option<String>,
        enrolment_code: Option<String>,
        enrolment_copied: bool,
        enrolment_ready: bool,
    },
    LeaveGroup(String),
    ConversationDetails(String),
    NewDm {
        group_mode: bool,
        add_to_channel_id: Option<String>,
        selected_ids: Vec<String>,
    },
    SafetyNumber {
        peer_name: String,
        peer_id: String,
        number: Option<String>,
        loading: bool,
        error: Option<String>,
        copied: bool,
    },
}

pub struct WorkspaceView {
    focus_handle: FocusHandle,
    api: ApiClient,
    e2ee: Arc<E2eeManager>,
    e2ee_status: E2eeStatus,
    channel_e2ee_cache: HashMap<String, bool>,
    decrypted_by_id: HashMap<String, DecryptedMessage>,
    decrypt_errors_by_id: HashMap<String, String>,
    image_cache: HashMap<String, Option<Arc<Image>>>,
    thumbhash_cache: HashMap<String, Option<Arc<RenderImage>>>,
    mic_muted: bool,
    deafened: bool,
    config: AppConfig,
    user: SelfUser,
    vanity_beta_access: bool,
    current_track: Option<MediaTrack>,
    theme: Theme,
    realtime: Option<RealtimeClient>,
    realtime_shared: Arc<RwLock<Option<RealtimeClient>>>,
    connection_state: String,
    notifications_enabled: bool,
    game_presence_enabled: Arc<AtomicBool>,
    detected_game: Arc<RwLock<Option<DetectedGame>>>,
    poller_stop: Arc<AtomicBool>,
    nav: NavSection,
    pane: MainPane,
    friends_tab: FriendsTab,
    show_members: bool,
    servers: Vec<Server>,
    server_details: HashMap<String, ServerDetail>,
    conversations: Vec<Conversation>,
    friends: Vec<Friend>,
    friend_requests: FriendRequests,
    blocked_user_ids: HashSet<String>,
    messages_by_channel: HashMap<String, Vec<Message>>,
    next_cursor_by_channel: HashMap<String, Option<String>>,
    drafts_by_channel: HashMap<String, String>,
    unreads_by_channel: HashMap<String, UnreadEntry>,
    typing_by_channel: HashMap<String, HashMap<String, (String, Option<String>, Instant)>>,
    last_typing_sent: Option<Instant>,
    active_joined_channel: Option<String>,
    message_scroll: ScrollHandle,
    replying_to: Option<Message>,
    editing_message: Option<Message>,
    quick_react_message_id: Option<String>,
    pending_attachments: Vec<PendingAttachment>,
    attachment_expires: HashMap<String, String>,
    dismissed_orangcalc: Option<String>,
    dismissed_instadownload: Option<String>,
    dismissed_orangmove: Option<String>,
    dismissed_orangmate: Option<String>,
    instadownload_busy: bool,
    pins_open: bool,
    pinned_messages: Vec<Message>,
    pins_loading: bool,
    profile_popover: Option<ProfilePopoverState>,
    server_dropdown_open: bool,
    context_menu: Option<menus::ContextMenuState>,
    picker_open: Option<picker::PickerTab>,
    picker_search_input: Entity<TextInput>,
    all_emojis: Vec<ServerEmoji>,
    gif_results: Vec<GifItem>,
    gif_loading: bool,
    voice_recorder: Option<VoiceRecorder>,
    voice_sending: bool,
    audio_player: AudioPlayer,
    call_engine: CallEngine,
    pending_call_meta: Option<(String, String, bool, bool)>,
    incoming_call: Option<calls::IncomingCallState>,
    all_sounds: Vec<ServerSound>,
    soundboard_popup_open: bool,
    call_ticker_running: Arc<AtomicBool>,
    search_open: bool,
    search_channel_only: bool,
    search_input: Entity<TextInput>,
    search_results: Vec<Message>,
    search_loading: bool,
    search_error: Option<String>,
    search_executed: bool,
    pending_enrolment: Option<crate::e2ee::EnrolmentAdoption>,
    pending_approver_handshake: Option<crate::e2ee::ApproverHandshake>,
    active_modal: Option<WorkspaceModal>,
    modal_primary_input: Entity<TextInput>,
    modal_secondary_input: Entity<TextInput>,
    server_settings_tag_input: Entity<TextInput>,
    server_settings_vanity_input: Entity<TextInput>,
    role_name_input: Entity<TextInput>,
    modal_busy: bool,
    modal_error: Option<String>,
    composer_input: Entity<TextInput>,
    add_friend_input: Entity<TextInput>,
    status_banner: Option<String>,
    loading_messages: bool,
    loading_older: bool,
}

impl Focusable for WorkspaceView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<WorkspaceEvent> for WorkspaceView {}

impl WorkspaceView {
    pub fn new(
        api: ApiClient,
        user: SelfUser,
        access_token: String,
        e2ee: Arc<E2eeManager>,
        theme: Theme,
        config: AppConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer_input =
            cx.new(|cx| TextInput::new("Message channel...", false, theme, cx));
        let add_friend_input =
            cx.new(|cx| TextInput::new("Enter username to add friend...", false, theme, cx));
        let search_input =
            cx.new(|cx| TextInput::new("Search messages...", false, theme, cx));
        let modal_primary_input = cx.new(|cx| TextInput::new("", false, theme, cx));
        let modal_secondary_input = cx.new(|cx| TextInput::new("", false, theme, cx));
        let server_settings_tag_input =
            cx.new(|cx| TextInput::new("2-4 chars (e.g. ORNG)", false, theme, cx));
        let server_settings_vanity_input =
            cx.new(|cx| TextInput::new("custom-slug (optional)", false, theme, cx));
        let role_name_input = cx.new(|cx| TextInput::new("Role name", false, theme, cx));
        let picker_search_input = cx.new(|cx| TextInput::new("Search emojis...", false, theme, cx));

        cx.subscribe(&picker_search_input, |this, _, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Submit(q) => {
                if this.picker_open == Some(picker::PickerTab::Gif) {
                    this.fetch_picker_gifs(q.clone(), cx);
                }
            }
            TextInputEvent::Changed(_) => cx.notify(),
            TextInputEvent::Escape => {
                this.picker_open = None;
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(&composer_input, |this, _, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Submit(_) => this.submit_composer(cx),
            TextInputEvent::Changed(text) => this.on_composer_changed(text, cx),
            TextInputEvent::Escape => this.cancel_composer_mode(cx),
        })
        .detach();

        cx.subscribe(&add_friend_input, |this, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                this.send_friend_request(cx);
            }
        })
        .detach();

        cx.subscribe(&search_input, |this, _, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Submit(_) => this.run_search(cx),
            TextInputEvent::Escape => {
                this.search_open = false;
                cx.notify();
            }
            TextInputEvent::Changed(_) => {}
        })
        .detach();

        cx.subscribe(&modal_primary_input, |this, _, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Submit(_) => this.submit_modal(cx),
            TextInputEvent::Escape => this.close_modal(cx),
            TextInputEvent::Changed(_) => cx.notify()
        })
        .detach();

        cx.subscribe(&modal_secondary_input, |this, _, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Submit(_) => this.submit_modal(cx),
            TextInputEvent::Escape => this.close_modal(cx),
            TextInputEvent::Changed(_) => {}
        })
        .detach();

        platform::set_media_presence_enabled(config.orangplayer_presence);
        let game_presence_enabled = Arc::new(AtomicBool::new(
            config.game_presence_enabled && user.game_activity.unwrap_or(true),
        ));
        let detected_game = Arc::new(RwLock::new(None));
        let poller_stop = Arc::new(AtomicBool::new(false));
        let realtime_shared = Arc::new(RwLock::new(None));

        let initial_e2ee_status = e2ee.status();
        let initial_track = platform::current_media_track();
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            api,
            e2ee,
            e2ee_status: initial_e2ee_status,
            channel_e2ee_cache: HashMap::new(),
            decrypted_by_id: HashMap::new(),
            decrypt_errors_by_id: HashMap::new(),
            image_cache: HashMap::new(),
            thumbhash_cache: HashMap::new(),
            mic_muted: config.join_muted,
            deafened: false,
            config: config.clone(),
            user,
            vanity_beta_access: false,
            current_track: initial_track.clone(),
            theme,
            realtime: None,
            realtime_shared,
            connection_state: "connecting".into(),
            notifications_enabled: config.notifications_enabled,
            game_presence_enabled,
            detected_game,
            poller_stop,
            nav: NavSection::Home,
            pane: MainPane::Friends,
            friends_tab: FriendsTab::All,
            show_members: true,
            servers: Vec::new(),
            server_details: HashMap::new(),
            conversations: Vec::new(),
            friends: Vec::new(),
            friend_requests: FriendRequests::default(),
            blocked_user_ids: HashSet::new(),
            messages_by_channel: HashMap::new(),
            next_cursor_by_channel: HashMap::new(),
            drafts_by_channel: HashMap::new(),
            unreads_by_channel: HashMap::new(),
            typing_by_channel: HashMap::new(),
            last_typing_sent: None,
            active_joined_channel: None,
            message_scroll: ScrollHandle::new(),
            replying_to: None,
            editing_message: None,
            quick_react_message_id: None,
            pending_attachments: Vec::new(),
            attachment_expires: HashMap::new(),
            dismissed_orangcalc: None,
            dismissed_instadownload: None,
            dismissed_orangmove: None,
            dismissed_orangmate: None,
            instadownload_busy: false,
            pins_open: false,
            pinned_messages: Vec::new(),
            pins_loading: false,
            profile_popover: None,
            server_dropdown_open: false,
            context_menu: None,
            picker_open: None,
            picker_search_input,
            all_emojis: Vec::new(),
            gif_results: Vec::new(),
            gif_loading: false,
            voice_recorder: None,
            voice_sending: false,
            audio_player: AudioPlayer::new(),
            call_engine: CallEngine::new(),
            pending_call_meta: None,
            incoming_call: None,
            all_sounds: Vec::new(),
            soundboard_popup_open: false,
            call_ticker_running: Arc::new(AtomicBool::new(false)),
            search_open: false,
            search_channel_only: true,
            search_input,
            search_results: Vec::new(),
            search_loading: false,
            search_error: None,
            search_executed: false,
            pending_enrolment: None,
            pending_approver_handshake: None,
            active_modal: None,
            modal_primary_input,
            modal_secondary_input,
            server_settings_tag_input,
            server_settings_vanity_input,
            role_name_input,
            modal_busy: false,
            modal_error: None,
            composer_input,
            add_friend_input,
            status_banner: None,
            loading_messages: false,
            loading_older: false,
        };

        let self_av = view.user.user.avatar_url.clone();
        let self_bn = view.user.user.banner_url.clone();
        view.prefetch_user_media(self_av.as_deref(), self_bn.as_deref(), cx);
        if let Some(art) = initial_track.as_ref().and_then(|tr| tr.art_url.as_deref()) {
            view.ensure_image_loaded(art.to_string(), String::new(), cx);
        }
        view.load_initial_data(cx);
        view.load_account_extras(cx);
        view.bootstrap_e2ee(cx);
        view.connect_realtime(access_token, cx);
        view.start_game_presence_poller();
        view.start_media_ui_ticker(cx);
        view
    }

    pub fn detected_game(&self) -> Option<DetectedGame> {
        self.detected_game.read().ok().and_then(|g| g.clone())
    }

    fn bootstrap_e2ee(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let status = e2ee.bootstrap(&api).await;
            let _ = tx.send(status).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(status) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    let is_ready = matches!(status, E2eeStatus::Ready { .. });
                    view.e2ee_status = status;
                    if is_ready {
                        view.decrypt_errors_by_id.clear();
                        if let Some(cid) = view.active_channel_id().map(str::to_string) {
                            if let Some(msgs) = view.messages_by_channel.get(&cid).cloned() {
                                view.trigger_decrypt_messages(cid, msgs, cx);
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn resolved_message_text(&self, msg: &Message) -> Option<String> {
        if !msg.is_encrypted() {
            return Some(msg.content.clone());
        }
        if let Some(dec) = self.decrypted_by_id.get(&msg.id) {
            return Some(dec.text.clone());
        }
        self.e2ee.cached_plaintext(&msg.id)
    }

    fn trigger_decrypt_messages(
        &mut self,
        channel_id: String,
        msgs: Vec<Message>,
        cx: &mut Context<Self>,
    ) {
        let mut to_decrypt = Vec::new();
        for m in msgs {
            if !m.is_encrypted() {
                continue;
            }
            if self.decrypted_by_id.contains_key(&m.id) {
                continue;
            }
            if let Some(cached) = self.e2ee.cached_decrypted(&m.id) {
                self.decrypted_by_id.insert(m.id.clone(), cached);
                self.decrypt_errors_by_id.remove(&m.id);
                continue;
            }
            to_decrypt.push(m);
        }
        if to_decrypt.is_empty() {
            return;
        }
        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let cid = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let results = e2ee.decrypt_messages(&api, &cid, &to_decrypt).await;
            let _ = tx.send(results).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(results) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    for (id, res) in results {
                        match res {
                            Ok(dec) => {
                                view.decrypted_by_id.insert(id.clone(), dec);
                                view.decrypt_errors_by_id.remove(&id);
                            }
                            Err(err) => {
                                view.decrypt_errors_by_id.insert(id, err);
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn dm_peer_for_channel(&self, channel_id: &str) -> Option<(String, String)> {
        let conv = self.conversations.iter().find(|c| c.id == channel_id && c.kind == "dm")?;
        let peer = conv
            .participants
            .iter()
            .find(|u| u.id != self.user.user.id)?;
        let name = if peer.display_name.is_empty() {
            peer.username.clone()
        } else {
            peer.display_name.clone()
        };
        Some((peer.id.clone(), name))
    }

    fn open_link_device_modal(&mut self, cx: &mut Context<Self>) {
        self.modal_busy = false;
        self.modal_error = None;
        self.modal_primary_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder("Or paste code from Web / Android", cx);
        });
        self.active_modal = Some(WorkspaceModal::LinkDevice {
            sas: None,
            status_text: Some("Generating transfer code...".into()),
            enrolment_code: None,
            enrolment_copied: false,
            enrolment_ready: false,
        });
        cx.notify();

        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let (tx, rx) = async_channel::bounded(1);
        let (adopt_tx, adopt_rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            match e2ee.begin_enrolment(&api, "OrangChat Linux").await {
                Ok(session) => {
                    let _ = tx.send(Ok(session.qr.clone())).await;
                    let res = e2ee.await_enrolment_handshake(&api, session).await;
                    let _ = adopt_tx.send(res).await;
                }
                Err(e) => {
                    let _ = tx.send(Err(e)).await;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::LinkDevice {
                        enrolment_code,
                        status_text,
                        ..
                    }) = &mut view.active_modal
                    {
                        match res {
                            Ok(qr) => {
                                *enrolment_code = Some(qr);
                                *status_text = Some(
                                    "Waiting for you to paste this code on Web or Android..."
                                        .into(),
                                );
                            }
                            Err(e) => {
                                *status_text = None;
                                view.modal_error = Some(e);
                            }
                        }
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            if let Ok(res) = adopt_rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::LinkDevice {
                        sas,
                        status_text,
                        enrolment_ready,
                        ..
                    }) = &mut view.active_modal
                    {
                        match res {
                            Ok(adoption) => {
                                *sas = Some(adoption.sas.clone());
                                *enrolment_ready = true; view.pending_enrolment = Some(adoption);
                                *status_text = Some(
                                    "Compare this 6-digit code with your other device, then click Confirm & Finish."
                                        .into(),
                                );
                            }
                            Err(e) => {
                                *status_text = Some(e);
                            }
                        }
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn finish_enrolment_link(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        if !matches!(self.active_modal, Some(WorkspaceModal::LinkDevice { enrolment_ready: true, .. })) { return; }
        let Some(adoption) = self.pending_enrolment.take() else { return; };
        if let Some(WorkspaceModal::LinkDevice { enrolment_ready, .. }) = &mut self.active_modal {
            *enrolment_ready = false;
        }
        self.modal_busy = true;
        self.modal_error = None;
        if let Some(WorkspaceModal::LinkDevice { status_text, .. }) = &mut self.active_modal {
            *status_text = Some("Finishing device link...".into());
        }
        cx.notify();

        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.finish_enrolment(&api, adoption).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(status) => {
                            view.e2ee_status = status;
                            view.active_modal = None;
                            view.modal_error = None;
                            view.decrypt_errors_by_id.clear();
                            view.status_banner = Some(
                                "Device linked. End-to-end encryption is now active.".into(),
                            );
                            if let Some(cid) = view.active_channel_id().map(str::to_string) {
                                if let Some(msgs) = view.messages_by_channel.get(&cid).cloned() {
                                    view.trigger_decrypt_messages(cid, msgs, cx);
                                }
                            }
                        }
                        Err(e) => {
                            view.modal_error = Some(e);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_new_dm_modal(&mut self, group_mode: bool, add_to_channel_id: Option<String>, cx: &mut Context<Self>) {
        self.modal_busy = false;
        self.modal_error = None;
        self.modal_primary_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder("Search friends by name or username", cx);
        });
        self.active_modal = Some(WorkspaceModal::NewDm {
            group_mode,
            add_to_channel_id,
            selected_ids: Vec::new(),
        });
        cx.notify();
    }

    fn submit_new_dm(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let (group_mode, add_to, selected_ids) = match &self.active_modal {
            Some(WorkspaceModal::NewDm {
                add_to_channel_id,
                selected_ids, group_mode,
            }) => (*group_mode, add_to_channel_id.clone(), selected_ids.clone()),
            _ => return,
        };
        if selected_ids.is_empty() || (group_mode && add_to.is_none() && selected_ids.len() < 2) {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = if let Some(cid) = add_to {
                api.add_dm_participants(&cid, &selected_ids).await
            } else {
                api.create_dm(&selected_ids).await
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(conv) => {
                            let cid = conv.id.clone();
                            view.upsert_dm(conv, cx);
                            view.active_modal = None;
                            view.select_channel(cid, true, cx);
                        }
                        Err(e) => {
                            view.modal_error = Some(e.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn leave_group_dm(&mut self, channel_id: String, cx: &mut Context<Self>) {
        if self.modal_busy { return; }
        self.modal_busy = true; cx.notify();
        let api = self.api.clone();
        let cid = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.leave_dm(&cid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            view.modal_busy = false; view.close_modal(cx);
                            view.remove_dm(&channel_id, cx);
                        }
                        Err(e) => {
                            view.modal_busy = false; view.modal_error = Some(e.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn submit_link_device(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let code = self.modal_primary_input.read(cx).value().trim().to_string();
        if code.is_empty() {
            self.modal_error = Some("Paste the transfer code from your existing device.".into());
            cx.notify();
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        self.active_modal = Some(WorkspaceModal::LinkDevice {
            sas: None,
            status_text: Some("Connecting to approving device...".into()),
            enrolment_code: None,
            enrolment_copied: false,
            enrolment_ready: false,
        });
        cx.notify();

        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let e2ee_poll = self.e2ee.clone();
        let stop_poll = Arc::new(AtomicBool::new(false));
        let stop_poll_worker = stop_poll.clone();
        let (tx, rx) = async_channel::bounded(1);
        let (sas_tx, sas_rx) = async_channel::unbounded::<Option<String>>();

        crate::runtime::spawn(async move {
            let res = e2ee
                .parse_and_accept_code(&api, &code, "OrangChat Linux")
                .await;
            stop_poll_worker.store(true, Ordering::Relaxed);
            let _ = tx.send(res).await;
        });

        crate::runtime::spawn(async move {
            let mut last: Option<String> = None;
            let mut interval = tokio::time::interval(Duration::from_millis(350));
            while !stop_poll.load(Ordering::Relaxed) {
                interval.tick().await;
                let cur = e2ee_poll.active_transfer_sas();
                if cur != last {
                    last = cur.clone();
                    if sas_tx.send(cur).await.is_err() {
                        break;
                    }
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Ok(sas) = sas_rx.recv().await {
                let ok = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::LinkDevice {
                        sas: slot,
                        status_text,
                        ..
                    }) = &mut view.active_modal
                    {
                        *slot = sas.clone();
                        if sas.is_some() {
                            *status_text = Some(
                                "Confirm this 6-digit code matches on your other device and approve."
                                    .into(),
                            );
                        }
                        cx.notify();
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(CodeLinkOutcome::Linked(status)) => {
                            view.e2ee_status = status;
                            view.active_modal = None;
                            view.modal_error = None;
                            view.decrypt_errors_by_id.clear();
                            view.status_banner = Some(
                                "Device linked. End-to-end encryption is now active.".into(),
                            );
                            if let Some(cid) = view.active_channel_id().map(str::to_string) {
                                if let Some(msgs) = view.messages_by_channel.get(&cid).cloned() {
                                    view.trigger_decrypt_messages(cid, msgs, cx);
                                }
                            }
                        }
                        Ok(CodeLinkOutcome::ApproverReady(hs)) => {
                            let sas_code = hs.sas.clone();
                            view.pending_approver_handshake = Some(hs);
                            view.modal_secondary_input.update(cx, |i, cx| {
                                i.clear(cx);
                                i.set_placeholder("Enter 2FA / security code to approve", cx);
                            });
                            if let Some(WorkspaceModal::LinkDevice {
                                sas, status_text, ..
                            }) = &mut view.active_modal
                            {
                                *sas = Some(sas_code);
                                *status_text = Some(
                                    "Enrolment code accepted! Verify the 6-digit SAS matches on the new device, enter your 2FA code below, and click Approve Device."
                                        .into(),
                                );
                            }
                        }
                        Err(e) => {
                            view.modal_error = Some(e);
                            if let Some(WorkspaceModal::LinkDevice {
                                sas, status_text, ..
                            }) = &mut view.active_modal
                            {
                                *sas = None;
                                *status_text = None;
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn approve_pending_device_transfer(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(hs) = self.pending_approver_handshake.clone() else {
            return;
        };
        let sec_code = self.modal_secondary_input.read(cx).value().trim().to_string();
        if sec_code.is_empty() {
            self.modal_error = Some("Enter your 2FA / security code to approve.".into());
            cx.notify();
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();

        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.finish_approver_transfer(&api, &hs, &sec_code, None).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(dev) => {
                            view.pending_approver_handshake = None;
                            view.active_modal = None;
                            view.status_banner = Some(format!(
                                "Authorized device '{}'. Keys transferred.",
                                dev.name
                            ));
                        }
                        Err(e) => view.modal_error = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_safety_number_modal(
        &mut self,
        peer_id: String,
        peer_name: String,
        cx: &mut Context<Self>,
    ) {
        self.modal_busy = false;
        self.modal_error = None;
        self.active_modal = Some(WorkspaceModal::SafetyNumber {
            peer_name,
            peer_id: peer_id.clone(),
            number: None,
            loading: true,
            error: None,
            copied: false,
        });
        cx.notify();

        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let target_peer = peer_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.safety_number(&api, &target_peer).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::SafetyNumber {
                        peer_id: cur_id,
                        number,
                        loading,
                        error,
                        ..
                    }) = &mut view.active_modal
                    {
                        if cur_id == &peer_id {
                            *loading = false;
                            match res {
                                Ok(num) => *number = Some(num),
                                Err(e) => *error = Some(e),
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn resolve_media_url(&self, raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("file://")
        {
            return Some(trimmed.to_string());
        }
        let base = self.api.base_url();
        let base_trim = base.trim_end_matches('/');
        if trimmed.starts_with('/') {
            Some(format!("{base_trim}{trimmed}"))
        } else {
            Some(format!("{base_trim}/{trimmed}"))
        }
    }

    fn cached_image(&self, url: Option<&str>) -> Option<Arc<Image>> {
        let resolved = self.resolve_media_url(url?)?;
        self.image_cache.get(&resolved).and_then(|o| o.clone())
    }

    fn ensure_image_loaded(&mut self, raw_url: String, content_type: String, cx: &mut Context<Self>) {
        let Some(full_url) = self.resolve_media_url(&raw_url) else {
            return;
        };
        if self.image_cache.contains_key(&full_url) {
            return;
        }
        self.image_cache.insert(full_url.clone(), None);
        let url_req = full_url.clone();
        let api_base = self.api.base_url();
        let token = self.api.access_token();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let fetched = if url_req.starts_with("file://") {
                let path = url::Url::parse(&url_req)
                    .ok()
                    .and_then(|u| u.to_file_path().ok())
                    .or_else(|| {
                        url_req
                            .strip_prefix("file://")
                            .map(std::path::PathBuf::from)
                    });
                if let Some(p) = path {
                    let read_res = tokio::task::spawn_blocking(move || std::fs::read(&p)).await;
                    match read_res {
                        Ok(Ok(bytes)) if !bytes.is_empty() && bytes.len() <= 16 * 1024 * 1024 => {
                            let fmt = guess_image_format(&content_type, &url_req, &bytes);
                            Some(Arc::new(Image::from_bytes(fmt, bytes)))
                        }
                        _ => None,
                    }
                } else {
                    None
                }
            } else {
                let client = reqwest::Client::new();
                let mut req = client.get(&url_req);
                if url::Url::parse(&url_req)
                    .ok()
                    .zip(url::Url::parse(&api_base).ok())
                    .is_some_and(|(url, base)| url.origin() == base.origin())
                {
                    if let Some(tok) = token {
                        req = req.bearer_auth(tok);
                    }
                }
                match req.send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let ct = resp
                            .headers()
                            .get(reqwest::header::CONTENT_TYPE)
                            .and_then(|v| v.to_str().ok())
                            .map(str::to_string)
                            .unwrap_or(content_type);
                        match resp.bytes().await {
                            Ok(bytes) if !bytes.is_empty() && bytes.len() <= 16 * 1024 * 1024 => {
                                let trimmed = bytes
                                    .iter()
                                    .skip_while(|b| b.is_ascii_whitespace())
                                    .copied()
                                    .take(6)
                                    .collect::<Vec<u8>>();
                                if ct.to_ascii_lowercase().contains("svg")
                                    || trimmed.starts_with(b"<")
                                {
                                    None
                                } else {
                                    let fmt = guess_image_format(&ct, &url_req, &bytes);
                                    Some(Arc::new(Image::from_bytes(fmt, bytes.to_vec())))
                                }
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                }
            };
            let _ = tx.send((url_req, fetched)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((url, img_opt)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.image_cache.insert(url, img_opt);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn prefetch_user_media(
        &mut self,
        avatar_url: Option<&str>,
        banner_url: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if let Some(av) = avatar_url {
            self.ensure_image_loaded(av.to_string(), String::new(), cx);
        }
        if let Some(bn) = banner_url {
            self.ensure_image_loaded(bn.to_string(), String::new(), cx);
        }
    }

    fn preload_message_images(&mut self, msgs: &[Message], cx: &mut Context<Self>) {
        for m in msgs {
            self.prefetch_user_media(m.author.avatar_url.as_deref(), None, cx);
            for att in &m.attachments {
                if is_image_attachment(&att.content_type, &att.filename) {
                    self.ensure_image_loaded(att.url.clone(), att.content_type.clone(), cx);
                }
            }
        }
    }

    fn render_avatar_img(
        &self,
        url: Option<&str>,
        fallback_name: &str,
        size_px: f32,
        t: Theme,
    ) -> gpui::Div {
        let base = div()
            .size(px(size_px))
            .overflow_hidden()
            .bg(t.surface_3)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0();
        if let Some(img_arc) = self.cached_image(url) {
            base.child(
                img(img_arc)
                    .size(px(size_px))
                    .object_fit(gpui::ObjectFit::Cover),
            )
        } else {
            let styled = if size_px >= 60.0 {
                base.text_lg().font_weight(gpui::FontWeight::BOLD)
            } else if size_px >= 38.0 {
                base.text_xs().font_weight(gpui::FontWeight::BOLD)
            } else {
                base.text_xs().font_weight(gpui::FontWeight::SEMIBOLD)
            };
            styled.text_color(t.ink).child(Self::initials(fallback_name))
        }
    }

    pub fn update_config(&mut self, config: AppConfig, cx: &mut Context<Self>) {
        self.notifications_enabled = config.notifications_enabled;
        self.set_game_presence_enabled(config.game_presence_enabled);
        platform::set_media_presence_enabled(config.orangplayer_presence);
        if !config.orangplayer_presence {
            self.current_track = None;
        }
        self.config = config;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn set_notifications_enabled(&mut self, enabled: bool) {
        self.notifications_enabled = enabled;
    }

    pub fn set_game_presence_enabled(&mut self, enabled: bool) {
        self.game_presence_enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            if let Ok(mut slot) = self.detected_game.write() {
                *slot = None;
            }
            if let Some(rt) = &self.realtime {
                rt.report_game_activity(None, None);
            }
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        for input in [
            &self.composer_input,
            &self.add_friend_input,
            &self.search_input,
            &self.modal_primary_input,
            &self.modal_secondary_input,
            &self.server_settings_tag_input,
            &self.server_settings_vanity_input,
            &self.role_name_input,
            &self.picker_search_input,
        ] {
            input.update(cx, |i, cx| i.set_theme(theme, cx));
        }
        cx.notify();
    }

    fn load_account_extras(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let url = format!("{}/api/auth/me", api.base_url());
            let client = reqwest::Client::new();
            let mut req = client
                .get(&url)
                .header("X-Client-Platform", "desktop")
                .header("X-Client-Version", env!("CARGO_PKG_VERSION"));
            if let Some(tok) = api.access_token() {
                req = req.bearer_auth(tok);
            }
            let out = if let Ok(res) = req.send().await {
                if res.status().is_success() {
                    res.json::<serde_json::Value>().await.ok()
                } else {
                    None
                }
            } else {
                None
            };
            let _ = tx.send(out).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some(val)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.vanity_beta_access = val
                        .get("vanityBetaAccess")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_media_ui_ticker(&mut self, cx: &mut Context<Self>) {
        let stop = self.poller_stop.clone();
        let (tx, rx) = async_channel::unbounded::<Option<MediaTrack>>();
        crate::runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(4));
            let mut last: Option<MediaTrack> = None;
            loop {
                interval.tick().await;
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let cur = platform::current_media_track();
                if cur != last {
                    last = cur.clone();
                    if tx.send(cur).await.is_err() {
                        break;
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(track) = rx.recv().await {
                let updated = this.update(cx, |view, cx| {
                    if let Some(art) = track.as_ref().and_then(|tr| tr.art_url.as_deref()) {
                        view.ensure_image_loaded(art.to_string(), String::new(), cx);
                    }
                    if let Some(rt) = &view.realtime {
                        let url = track.as_ref().and_then(|tr| tr.url.clone());
                        rt.report_listening_activity_with_url(track.as_ref(), url);
                    }
                    view.current_track = track;
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn update_user(&mut self, user: SelfUser, cx: &mut Context<Self>) {
        let av = user.user.avatar_url.clone();
        let bn = user.user.banner_url.clone();
        self.user = user;
        self.prefetch_user_media(av.as_deref(), bn.as_deref(), cx);
        cx.notify();
    }

    pub fn update_presence(&mut self, status: String, cx: &mut Context<Self>) {
        self.user.user.status = status.clone();
        if let Some(rt) = &self.realtime {
            rt.update_presence(&status);
        }
        cx.notify();
    }

    pub fn disconnect_realtime(&mut self) {
        self.poller_stop.store(true, Ordering::Relaxed);
        if let Ok(mut slot) = self.realtime_shared.write() {
            *slot = None;
        }
        if let Some(rt) = self.realtime.take() {
            crate::runtime::spawn(async move {
                rt.disconnect().await;
            });
        }
    }

    fn start_game_presence_poller(&self) {
        let enabled_flag = self.game_presence_enabled.clone();
        let stop_flag = self.poller_stop.clone();
        let detected_slot = self.detected_game.clone();
        let rt_slot = self.realtime_shared.clone();

        crate::runtime::spawn(async move {
            let registry = GameRegistry::load_embedded();
            let mut last_reported: Option<String> = None;
            let mut interval = tokio::time::interval(Duration::from_secs(15));

            loop {
                interval.tick().await;
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                if !enabled_flag.load(Ordering::Relaxed) {
                    if last_reported.is_some() {
                        last_reported = None;
                        if let Ok(mut g) = detected_slot.write() {
                            *g = None;
                        }
                        if let Ok(guard) = rt_slot.read() {
                            if let Some(rt) = guard.as_ref() {
                                rt.report_game_activity(None, None);
                            }
                        }
                    }
                    continue;
                }

                let reg = registry.clone();
                let found = tokio::task::spawn_blocking(move || reg.detect_running())
                    .await
                    .ok()
                    .flatten();

                let next_id = found.as_ref().map(|g| g.id.clone());
                if let Ok(mut g) = detected_slot.write() {
                    *g = found.clone();
                }

                if next_id != last_reported {
                    last_reported = next_id;
                    if let Ok(guard) = rt_slot.read() {
                        if let Some(rt) = guard.as_ref() {
                            match &found {
                                Some(game) => {
                                    rt.report_game_activity(Some(&game.id), Some(&game.name));
                                }
                                None => {
                                    rt.report_game_activity(None, None);
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    fn connect_realtime(&mut self, access_token: String, cx: &mut Context<Self>) {
        let server_url = self.api.base_url();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = RealtimeClient::connect(server_url, access_token).await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                match res {
                    Ok((client, events_rx)) => {
                        let _ = this.update(cx, |view, cx| {
                            if let Ok(mut slot) = view.realtime_shared.write() {
                                *slot = Some(client.clone());
                            }
                            view.realtime = Some(client);
                            view.connection_state = "connected".into();
                            if let MainPane::Channel { id, .. } = &view.pane {
                                if let Some(rt) = &view.realtime {
                                    rt.join_channel(id);
                                    view.active_joined_channel = Some(id.clone());
                                }
                            }
                            cx.notify();
                        });

                        while let Ok(ev) = events_rx.recv().await {
                            let ok = this.update(cx, |view, cx| {
                                view.handle_realtime_event(ev, cx);
                            });
                            if ok.is_err() {
                                break;
                            }
                        }
                    }
                    Err(err) => {
                        let _ = this.update(cx, |view, cx| {
                            view.connection_state = "disconnected".into();
                            view.status_banner = Some(err);
                            cx.notify();
                        });
                    }
                }
            }
        })
        .detach();
    }

    fn active_channel_id(&self) -> Option<&str> {
        match &self.pane {
            MainPane::Channel { id, .. } => Some(id.as_str()),
            MainPane::Friends => None,
        }
    }

    fn sync_badge_count(&self) {
        let total: u32 = self
            .unreads_by_channel
            .values()
            .map(|u| {
                if u.unread_count > 0 {
                    u.unread_count
                } else if u.unread {
                    1
                } else {
                    0
                }
            })
            .sum();
        platform::set_badge_count(total);
    }

    fn lookup_display_name(&self, user_id: &str) -> String {
        for detail in self.server_details.values() {
            if let Some(m) = detail.members.iter().find(|m| m.user.id == user_id) {
                return m
                    .nickname
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&m.user.display_name)
                    .to_string();
            }
        }
        for conv in &self.conversations {
            if let Some(u) = conv.participants.iter().find(|u| u.id == user_id) {
                return if u.display_name.is_empty() {
                    u.username.clone()
                } else {
                    u.display_name.clone()
                };
            }
        }
        for f in &self.friends {
            if f.user.id == user_id {
                return f.user.display_name.clone();
            }
        }
        "Someone".to_string()
    }

    fn channel_label_for_notification(&self, channel_id: &str) -> String {
        for detail in self.server_details.values() {
            if let Some(ch) = detail.channels.iter().find(|c| c.id == channel_id) {
                let ch_name = ch.name.as_deref().unwrap_or("channel");
                return format!("{} · #{}", detail.server.name, ch_name);
            }
        }
        if let Some(conv) = self.conversations.iter().find(|c| c.id == channel_id) {
            return format!("DM · {}", conv.display_title(&self.user.user.id));
        }
        "OrangChat".to_string()
    }

    fn handle_realtime_event(&mut self, ev: RealtimeEvent, cx: &mut Context<Self>) {
        match ev {
            RealtimeEvent::StateChanged(s) => {
                self.connection_state = s;
            }
            RealtimeEvent::MessageNew(msg) => {
                let is_active = self.active_channel_id() == Some(msg.channel_id.as_str());
                let is_from_other = msg.author.id != self.user.user.id;
                let channel_id = msg.channel_id.clone();

                if let Some(map) = self.typing_by_channel.get_mut(&channel_id) {
                    map.remove(&msg.author.id);
                }

                let entry = self
                    .messages_by_channel
                    .entry(channel_id.clone())
                    .or_default();
                if !entry.iter().any(|m| m.id == msg.id) {
                    entry.push(msg.clone());
                }
                if msg.is_encrypted() {
                    self.trigger_decrypt_messages(channel_id.clone(), vec![msg.clone()], cx);
                }
                self.preload_message_images(std::slice::from_ref(&msg), cx);

                if is_from_other && !is_active {
                    let unread = self
                        .unreads_by_channel
                        .entry(channel_id)
                        .or_insert_with(|| UnreadEntry {
                            channel_id: msg.channel_id.clone(),
                            server_id: None,
                            unread: true,
                            unread_count: 0,
                            mention_count: 0,
                        });
                    unread.unread = true;
                    unread.unread_count = unread.unread_count.saturating_add(1);
                    self.sync_badge_count();
                }
            }
            RealtimeEvent::MessageUpdated(msg) => {
                let is_enc = msg.is_encrypted();
                let cid = msg.channel_id.clone();
                let msg_clone = msg.clone();
                if let Some(list) = self.messages_by_channel.get_mut(&msg.channel_id) {
                    if let Some(existing) = list.iter_mut().find(|m| m.id == msg.id) {
                        *existing = msg;
                    }
                }
                if is_enc {
                    self.decrypted_by_id.remove(&msg_clone.id);
                    self.decrypt_errors_by_id.remove(&msg_clone.id);
                    self.trigger_decrypt_messages(cid, vec![msg_clone], cx);
                }
            }
            RealtimeEvent::MessageDeleted(del) => {
                if let Some(list) = self.messages_by_channel.get_mut(&del.channel_id) {
                    list.retain(|m| m.id != del.message_id);
                }
                if self
                    .replying_to
                    .as_ref()
                    .is_some_and(|m| m.id == del.message_id)
                {
                    self.replying_to = None;
                }
                if self
                    .editing_message
                    .as_ref()
                    .is_some_and(|m| m.id == del.message_id)
                {
                    self.editing_message = None;
                }
            }
            RealtimeEvent::Reaction(ev) => {
                self.apply_reaction_event(ev);
            }
            RealtimeEvent::UnreadActivity(act) => {
                if act.author_id != self.user.user.id
                    && self.active_channel_id() != Some(act.channel_id.as_str())
                {
                    let mentioned = act.mentions.iter().any(|id| id == &self.user.user.id);
                    let entry = self
                        .unreads_by_channel
                        .entry(act.channel_id.clone())
                        .or_insert_with(|| UnreadEntry {
                            channel_id: act.channel_id.clone(),
                            server_id: act.server_id.clone(),
                            unread: true,
                            unread_count: 0,
                            mention_count: 0,
                        });
                    entry.unread = true;
                    if entry.server_id.is_none() {
                        entry.server_id = act.server_id.clone();
                    }
                    entry.unread_count = entry.unread_count.saturating_add(1);
                    if mentioned {
                        entry.mention_count = entry.mention_count.saturating_add(1);
                    }
                    self.sync_badge_count();

                    if self.notifications_enabled {
                        let author_name = act
                            .author
                            .as_ref()
                            .map(|u| u.display_name.clone())
                            .unwrap_or_else(|| self.lookup_display_name(&act.author_id));
                        let location = self.channel_label_for_notification(&act.channel_id);
                        let title = format!("{author_name} ({location})");
                        let body = act
                            .preview
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or("Sent a message");
                        platform::show_notification(&title, body);
                        platform::flash_window();
                    }
                }
            }
            RealtimeEvent::ReadState(read) => {
                self.unreads_by_channel.remove(&read.channel_id);
                self.sync_badge_count();
            }
            RealtimeEvent::UnreadState(state) => {
                if state.unread || state.unread_count > 0 || state.mention_count > 0 {
                    self.unreads_by_channel
                        .insert(state.channel_id.clone(), state);
                } else {
                    self.unreads_by_channel.remove(&state.channel_id);
                }
                self.sync_badge_count();
            }
            RealtimeEvent::ConversationUpdated(conv) => self.upsert_dm(conv, cx),
            RealtimeEvent::ParticipantLeft { channel_id, user_id } => {
                if user_id == self.user.user.id { self.remove_dm(&channel_id, cx); }
                else if let Some(conv) = self.conversations.iter_mut().find(|c| c.id == channel_id) {
                    conv.participants.retain(|u| u.id != user_id);
                }
            }
            RealtimeEvent::ChannelUpdated(ch) => {
                if let Some(sid) = ch.server_id.as_ref() {
                    if let Some(existing) = self.server_details.get_mut(sid)
                        .and_then(|d| d.channels.iter_mut().find(|c| c.id == ch.id)) { *existing = ch; }
                } else { self.update_dm_media(ch,cx); }
            }
            RealtimeEvent::ChannelCreated(ch) => {
                if let Some(sid) = &ch.server_id {
                    if let Some(detail) = self.server_details.get_mut(sid) {
                        if !detail.channels.iter().any(|c| c.id == ch.id) {
                            detail.channels.push(ch);
                        }
                    }
                }
            }
            RealtimeEvent::ChannelDeleted(del) => {
                if let Some(detail) = self.server_details.get_mut(&del.server_id) {
                    detail.channels.retain(|c| c.id != del.channel_id);
                }
                self.messages_by_channel.remove(&del.channel_id);
                self.unreads_by_channel.remove(&del.channel_id);
            }
            RealtimeEvent::RoleCreated(role) => {
                if let Some(detail) = self.server_details.get_mut(&role.server_id) {
                    if !detail.roles.iter().any(|r| r.id == role.id) {
                        detail.roles.push(role);
                    }
                }
            }
            RealtimeEvent::RoleUpdated(role) => {
                if let Some(detail) = self.server_details.get_mut(&role.server_id) {
                    if let Some(existing) = detail.roles.iter_mut().find(|r| r.id == role.id) {
                        *existing = role;
                    }
                }
            }
            RealtimeEvent::Presence(p) => {
                for f in &mut self.friends {
                    if f.user.id == p.user_id {
                        f.user.status = p.status.clone();
                    }
                }
                for detail in self.server_details.values_mut() {
                    for m in &mut detail.members {
                        if m.user.id == p.user_id {
                            m.user.status = p.status.clone();
                        }
                    }
                }
            }
            RealtimeEvent::FriendRequest(req) => {
                if req.direction == "incoming" {
                    self.friend_requests.incoming.push(req);
                } else {
                    self.friend_requests.outgoing.push(req);
                }
            }
            RealtimeEvent::FriendAccepted(friend) => {
                let av = friend.user.avatar_url.clone();
                self.friends.push(friend);
                self.prefetch_user_media(av.as_deref(), None, cx);
            }
            RealtimeEvent::Typing(p) => {
                if p.user_id != self.user.user.id {
                    let display_name = self.lookup_display_name(&p.user_id);
                    let custom_text = p
                        .text
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    let expires = Instant::now() + TYPING_EXPIRE_AFTER;
                    self.typing_by_channel
                        .entry(p.channel_id.clone())
                        .or_default()
                        .insert(p.user_id.clone(), (display_name, custom_text, expires));

                    let ch_id = p.channel_id;
                    let uid = p.user_id;
                    let (tx, rx) = async_channel::bounded(1);
                    crate::runtime::spawn(async move {
                        tokio::time::sleep(TYPING_EXPIRE_AFTER + Duration::from_millis(150)).await;
                        let _ = tx.send(()).await;
                    });
                    cx.spawn(async move |this, cx| {
                        if rx.recv().await.is_ok() {
                            let _ = this.update(cx, |view, cx| {
                                let now = Instant::now();
                                if let Some(map) = view.typing_by_channel.get_mut(&ch_id) {
                                    if map.get(&uid).is_some_and(|(_, _, exp)| *exp <= now) {
                                        map.remove(&uid);
                                        cx.notify();
                                    }
                                }
                            });
                        }
                    })
                    .detach();
                }
            }
            RealtimeEvent::E2eeChanged => {
                self.e2ee.invalidate_caches();
                self.channel_e2ee_cache.clear();
                self.decrypt_errors_by_id.clear();
                self.bootstrap_e2ee(cx);
                if let Some(cid) = self.active_channel_id().map(str::to_string) {
                    if let Some(msgs) = self.messages_by_channel.get(&cid).cloned() {
                        self.trigger_decrypt_messages(cid, msgs, cx);
                    }
                }
            }
            RealtimeEvent::VoiceStateUpdate(state) => {
                self.call_engine.update_voice_state(state);
            }
            RealtimeEvent::VoiceForceLeave { channel_id } => {
                if channel_id.is_empty()
                    || self.call_engine.active_channel_id() == Some(channel_id.as_str())
                {
                    self.call_engine.leave();
                    self.call_ticker_running.store(false, Ordering::Relaxed);
                    self.soundboard_popup_open = false;
                    self.status_banner = Some("You were disconnected from voice.".into());
                }
            }
            RealtimeEvent::VoiceJoined {
                channel_id,
                token,
                url,
            } => {
                self.handle_voice_joined(channel_id, token, url, cx);
            }
            RealtimeEvent::VoiceJoinFailed {
                channel_id: _,
                error,
            } => {
                self.pending_call_meta = None;
                self.status_banner = Some(error);
            }
            RealtimeEvent::DmCallRinging {
                channel_id,
                caller_id,
                caller_name,
                video,
            } => {
                if caller_id != self.user.user.id {
                    self.incoming_call = Some(calls::IncomingCallState {
                        channel_id,
                        caller_id,
                        caller_name: caller_name.clone(),
                        video,
                    });
                    if self.notifications_enabled {
                        platform::show_notification(
                            if video {
                                "Incoming Video Call"
                            } else {
                                "Incoming Voice Call"
                            },
                            &format!("{caller_name} is calling you"),
                        );
                        platform::flash_window();
                    }
                }
            }
            RealtimeEvent::DmCallAccepted { channel_id, .. } => {
                if self
                    .incoming_call
                    .as_ref()
                    .is_some_and(|c| c.channel_id == channel_id)
                {
                    self.incoming_call = None;
                }
            }
            RealtimeEvent::DmCallEnded { channel_id, reason } => {
                if self
                    .incoming_call
                    .as_ref()
                    .is_some_and(|c| c.channel_id == channel_id)
                {
                    self.incoming_call = None;
                }
                if self.call_engine.active_channel_id() == Some(channel_id.as_str()) {
                    self.call_engine.leave();
                    self.call_ticker_running.store(false, Ordering::Relaxed);
                    self.soundboard_popup_open = false;
                    self.status_banner = Some(format!("Call ended ({reason})."));
                }
            }
            RealtimeEvent::SoundboardPlayed {
                channel_id: _,
                sound_id,
                user_id: _,
                url,
                volume,
            } => {
                if !self.deafened {
                    if let Some(resolved) = self.resolve_media_url(&url) {
                        let vol = (volume * self.config.output_volume).clamp(0.0, 1.0);
                        let _ = self.audio_player.play_url(&sound_id, &resolved, vol);
                    }
                }
            }
            RealtimeEvent::Error(e) => {
                self.status_banner = Some(e);
            }
        }
        cx.notify();
    }

    fn apply_reaction_event(&mut self, ev: ReactionEventPayload) {
        let Some(list) = self.messages_by_channel.get_mut(&ev.channel_id) else {
            return;
        };
        let Some(msg) = list.iter_mut().find(|m| m.id == ev.message_id) else {
            return;
        };
        let is_self = ev.user_id == self.user.user.id;

        if ev.added {
            if let Some(existing) = msg.reactions.iter_mut().find(|r| r.emoji == ev.emoji) {
                if is_self {
                    if !existing.me {
                        existing.count = existing.count.saturating_add(1);
                        existing.me = true;
                    }
                } else {
                    existing.count = existing.count.saturating_add(1);
                }
            } else {
                msg.reactions.push(Reaction {
                    emoji: ev.emoji,
                    count: 1,
                    me: is_self,
                });
            }
        } else if let Some(pos) = msg.reactions.iter().position(|r| r.emoji == ev.emoji) {
            let should_dec = if is_self {
                if msg.reactions[pos].me {
                    msg.reactions[pos].me = false;
                    true
                } else {
                    false
                }
            } else {
                true
            };
            if should_dec {
                msg.reactions[pos].count = msg.reactions[pos].count.saturating_sub(1);
                if msg.reactions[pos].count == 0 {
                    msg.reactions.remove(pos);
                }
            }
        }
    }

    fn load_initial_data(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let (servers, dms, friends, reqs, unreads, blocked) = tokio::join!(
                api.list_servers(),
                api.list_conversations(),
                api.list_friends(),
                api.list_friend_requests(),
                api.get_unreads(),
                api.list_blocked_users(),
            );
            let _ = tx.send((servers, dms, friends, reqs, unreads, blocked)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((servers, dms, friends, reqs, unreads, blocked)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Ok(s) = servers {
                        for srv in &s {
                            if let Some(icon) = srv.icon_url.as_deref() {
                                view.ensure_image_loaded(icon.to_string(), String::new(), cx);
                            }
                            if let Some(bn) = srv.banner_url.as_deref() {
                                view.ensure_image_loaded(bn.to_string(), String::new(), cx);
                            }
                        }
                        view.servers = s;
                    }
                    if let Ok(d) = dms {
                        let self_id = view.user.user.id.clone();
                        for conv in &d {
                            view.prefetch_user_media(conv.icon_url.as_deref(), conv.background_url.as_deref(), cx);
                            for p in &conv.participants {
                                if p.id != self_id {
                                    view.prefetch_user_media(p.avatar_url.as_deref(), None, cx);
                                }
                            }
                        }
                        view.conversations = d;
                    }
                    if let Ok(f) = friends {
                        for fr in &f {
                            view.prefetch_user_media(fr.user.avatar_url.as_deref(), None, cx);
                        }
                        view.friends = f;
                    }
                    if let Ok(r) = reqs {
                        for req in r.incoming.iter().chain(r.outgoing.iter()) {
                            view.prefetch_user_media(req.user.avatar_url.as_deref(), None, cx);
                        }
                        view.friend_requests = r;
                    }
                    if let Ok(b) = blocked {
                        view.blocked_user_ids = b.into_iter().map(|u| u.id).collect();
                    }
                    if let Ok(u) = unreads {
                        view.unreads_by_channel.clear();
                        for entry in u {
                            if entry.unread || entry.unread_count > 0 || entry.mention_count > 0 {
                                view.unreads_by_channel
                                    .insert(entry.channel_id.clone(), entry);
                            }
                        }
                        view.sync_badge_count();
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn select_server(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.nav = NavSection::Server(server_id.clone());
        self.search_open = false;
        if let Some(detail) = self.server_details.get(&server_id) {
            if let Some(first_text) = detail.channels.iter().find(|c| c.kind == "text") {
                let id = first_text.id.clone();
                self.select_channel(id, false, cx);
                return;
            }
        }

        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.get_server_detail(&server_id).await;
            let _ = tx.send((server_id, res)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((server_id, res)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(detail) => {
                            if let Some(icon) = detail.server.icon_url.as_deref() {
                                view.ensure_image_loaded(icon.to_string(), String::new(), cx);
                            }
                            for m in &detail.members {
                                view.prefetch_user_media(m.user.avatar_url.as_deref(), None, cx);
                            }
                            let first_text = detail
                                .channels
                                .iter()
                                .find(|c| c.kind == "text")
                                .map(|c| c.id.clone());
                            view.server_details.insert(server_id, detail);
                            if let Some(ch_id) = first_text {
                                view.select_channel(ch_id, false, cx);
                            }
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn select_channel(&mut self, channel_id: String, is_dm: bool, cx: &mut Context<Self>) {
        if self.editing_message.is_none() {
            if let Some(prev_id) = self.active_channel_id().map(str::to_string) {
                let text = self.composer_input.read(cx).value().to_string();
                if text.trim().is_empty() {
                    self.drafts_by_channel.remove(&prev_id);
                } else {
                    self.drafts_by_channel.insert(prev_id, text);
                }
            }
        }

        if let Some(prev) = self.active_joined_channel.take() {
            if prev != channel_id {
                if let Some(rt) = &self.realtime {
                    rt.leave_channel(&prev);
                }
            }
        }
        if let Some(rt) = &self.realtime {
            rt.join_channel(&channel_id);
        }
        self.active_joined_channel = Some(channel_id.clone());
        self.pane = MainPane::Channel {
            id: channel_id.clone(),
            is_dm,
        };
        self.status_banner = None;
        self.replying_to = None;
        self.editing_message = None;
        self.quick_react_message_id = None;
        self.last_typing_sent = None;

        self.unreads_by_channel.remove(&channel_id);
        self.sync_badge_count();
        {
            let api = self.api.clone();
            let cid = channel_id.clone();
            crate::runtime::spawn(async move {
                let _ = api.mark_read(&cid).await;
            });
        }

        let restored_draft = self
            .drafts_by_channel
            .get(&channel_id)
            .cloned()
            .unwrap_or_default();

        let (ch_header, _) = self.current_channel_header();
        let placeholder = if is_dm {
            format!("Message {ch_header}...")
        } else {
            format!("Message {ch_header}...")
        };

        self.composer_input.update(cx, |input, cx| {
            input.set_disabled(false, cx);
            input.set_value(restored_draft, cx);
            input.set_placeholder(placeholder, cx);
        });

        self.loading_messages = true;
        cx.notify();

        let api = self.api.clone();
        let e2ee = self.e2ee.clone();
        let cid_e2ee = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let (res, should_enc) = tokio::join!(
                api.get_messages(&channel_id, None),
                e2ee.should_encrypt_channel(&api, &cid_e2ee),
            );
            let _ = tx.send((channel_id, res, should_enc)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((channel_id, res, should_enc)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.loading_messages = false;
                    view.channel_e2ee_cache
                        .insert(channel_id.clone(), should_enc);
                    match res {
                        Ok(mut page) => {
                            page.items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
                            view.next_cursor_by_channel
                                .insert(channel_id.clone(), page.next_cursor);
                            let items_clone = page.items.clone();
                            view.messages_by_channel
                                .insert(channel_id.clone(), page.items);
                            view.trigger_decrypt_messages(channel_id, items_clone.clone(), cx);
                            view.preload_message_images(&items_clone, cx);
                            view.message_scroll.scroll_to_bottom();
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn load_older_messages(&mut self, channel_id: String, cx: &mut Context<Self>) {
        if self.loading_older {
            return;
        }
        let cursor = self
            .next_cursor_by_channel
            .get(&channel_id)
            .and_then(|c| c.clone())
            .or_else(|| {
                self.messages_by_channel
                    .get(&channel_id)
                    .and_then(|list| list.first())
                    .map(|m| m.id.clone())
            });
        let Some(cursor) = cursor else {
            return;
        };

        self.loading_older = true;
        cx.notify();

        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.get_messages(&channel_id, Some(&cursor)).await;
            let _ = tx.send((channel_id, res)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((channel_id, res)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.loading_older = false;
                    match res {
                        Ok(mut page) => {
                            page.items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
                            view.next_cursor_by_channel
                                .insert(channel_id.clone(), page.next_cursor);
                            let entry = view
                                .messages_by_channel
                                .entry(channel_id.clone())
                                .or_default();
                            let existing_ids: std::collections::HashSet<String> =
                                entry.iter().map(|m| m.id.clone()).collect();
                            let mut older: Vec<Message> = page
                                .items
                                .into_iter()
                                .filter(|m| !existing_ids.contains(&m.id))
                                .collect();
                            let older_clone = older.clone();
                            older.append(entry);
                            *entry = older;
                            view.trigger_decrypt_messages(channel_id, older_clone.clone(), cx);
                            view.preload_message_images(&older_clone, cx);
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn on_composer_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let (channel_id, is_dm) = match &self.pane {
            MainPane::Channel { id, is_dm } => (id.clone(), *is_dm),
            MainPane::Friends => return,
        };
        if self.editing_message.is_none() {
            if text.trim().is_empty() {
                self.drafts_by_channel.remove(&channel_id);
            } else {
                self.drafts_by_channel.insert(channel_id.clone(), text.to_string());
            }
        }
        if !is_dm
            && !text.trim().is_empty()
            && self.user.typing_indicators.unwrap_or(true)
            && self
                .last_typing_sent
                .is_none_or(|last| last.elapsed() >= TYPING_SEND_INTERVAL)
        {
            if let Some(rt) = &self.realtime {
                rt.send_typing(&channel_id);
                self.last_typing_sent = Some(Instant::now());
            }
        }
        cx.notify();
    }

    fn cancel_composer_mode(&mut self, cx: &mut Context<Self>) {
        if self.editing_message.take().is_some() {
            let restored = self
                .active_channel_id()
                .and_then(|id| self.drafts_by_channel.get(id).cloned())
                .unwrap_or_default();
            self.composer_input
                .update(cx, |i, cx| i.set_value(restored, cx));
            cx.notify();
            return;
        }
        if self.replying_to.take().is_some() {
            cx.notify();
        }
    }

    fn start_reply(&mut self, msg: Message, cx: &mut Context<Self>) {
        if self.editing_message.take().is_some() {
            let restored = self
                .active_channel_id()
                .and_then(|id| self.drafts_by_channel.get(id).cloned())
                .unwrap_or_default();
            self.composer_input
                .update(cx, |i, cx| i.set_value(restored, cx));
        }
        self.replying_to = Some(msg);
        self.quick_react_message_id = None;
        cx.notify();
    }

    fn start_edit(&mut self, msg: Message, cx: &mut Context<Self>) {
        if self.editing_message.is_none() {
            if let Some(cid) = self.active_channel_id().map(str::to_string) {
                let draft = self.composer_input.read(cx).value().to_string();
                if !draft.trim().is_empty() {
                    self.drafts_by_channel.insert(cid, draft);
                }
            }
        }
        self.replying_to = None;
        self.quick_react_message_id = None;
        let content = msg.content.clone();
        self.editing_message = Some(msg);
        self.composer_input
            .update(cx, |i, cx| i.set_value(content, cx));
        cx.notify();
    }

    fn submit_composer(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.editing_message.clone() {
            let new_content = self.composer_input.read(cx).value().trim().to_string();
            if new_content.is_empty() {
                self.status_banner = Some("Edited message cannot be empty.".into());
                cx.notify();
                return;
            }
            let Some(rt) = self.realtime.clone() else {
                self.status_banner = Some("Not connected to realtime server.".into());
                cx.notify();
                return;
            };
            self.editing_message = None;
            let restored = self
                .active_channel_id()
                .and_then(|id| self.drafts_by_channel.get(id).cloned())
                .unwrap_or_default();
            self.composer_input
                .update(cx, |i, cx| i.set_value(restored, cx));
            cx.notify();

            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                let res = rt
                    .edit_message(&target.channel_id, &target.id, &new_content)
                    .await;
                let _ = tx.send(res).await;
            });

            cx.spawn(async move |this, cx| {
                if let Ok(res) = rx.recv().await {
                    let _ = this.update(cx, |view, cx| {
                        match res {
                            Ok(updated) => {
                                if let Some(list) =
                                    view.messages_by_channel.get_mut(&updated.channel_id)
                                {
                                    if let Some(m) = list.iter_mut().find(|m| m.id == updated.id) {
                                        *m = updated;
                                    }
                                }
                            }
                            Err(e) => view.status_banner = Some(e),
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
            return;
        }

        self.send_message(cx);
    }

    fn send_message(&mut self, cx: &mut Context<Self>) {
        let (channel_id, is_dm) = match &self.pane {
            MainPane::Channel { id, is_dm } => (id.clone(), *is_dm),
            MainPane::Friends => return,
        };
        let content = self.composer_input.read(cx).value().trim().to_string();
        let attachment_ids: Vec<String> = self
            .pending_attachments
            .iter()
            .filter_map(|a| a.id.clone())
            .collect();
        if content.is_empty() && attachment_ids.is_empty() {
            return;
        }
        let has_encrypted_history = self
            .messages_by_channel
            .get(&channel_id)
            .is_some_and(|ms| ms.iter().any(|m| m.is_encrypted()));
        let cached_e2ee = self
            .channel_e2ee_cache
            .get(&channel_id)
            .copied()
            .unwrap_or(false);
        let try_e2ee = is_dm || cached_e2ee || has_encrypted_history;

        if try_e2ee && matches!(self.e2ee_status, E2eeStatus::NeedsDeviceLink { .. }) {
            self.open_link_device_modal(cx);
            return;
        }

        let reply_to_id = self.replying_to.take().map(|m| m.id);
        let staged = std::mem::take(&mut self.pending_attachments);
        for a in &staged {
            if let (Some(id), Some(exp)) = (&a.id, &a.expires_at) {
                self.attachment_expires.insert(id.clone(), exp.clone());
            }
        }
        self.drafts_by_channel.remove(&channel_id);
        self.composer_input.update(cx, |i, cx| i.clear(cx));
        self.last_typing_sent = None;
        cx.notify();

        if try_e2ee {
            let api = self.api.clone();
            let e2ee = self.e2ee.clone();
            let rt_opt = self.realtime.clone();
            let plain_for_cache = content.clone();
            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                let should_enc =
                    has_encrypted_history || e2ee.should_encrypt_channel(&api, &channel_id).await;
                if should_enc {
                    let res = match e2ee
                        .encrypt_message(&api, &channel_id, &content, reply_to_id.as_deref())
                        .await
                    {
                        Ok(sealed) => api
                            .send_encrypted_message(
                                &channel_id,
                                &sealed.ciphertext,
                                sealed.enc_epoch,
                                sealed.enc_version,
                                reply_to_id.as_deref(),
                                &attachment_ids,
                            )
                            .await
                            .map_err(|e| e.to_string()),
                        Err(e) => Err(e),
                    };
                    let _ = tx.send((true, res)).await;
                } else if attachment_ids.is_empty() {
                    let res = match rt_opt {
                        Some(rt) => {
                            rt.send_message(&channel_id, &content, reply_to_id.as_deref())
                                .await
                        }
                        None => Err("Not connected to realtime server.".into()),
                    };
                    let _ = tx.send((false, res)).await;
                } else {
                    let url = format!("{}/api/channels/{channel_id}/messages", api.base_url());
                    let mut body = json!({
                        "content": content,
                        "attachmentIds": attachment_ids,
                    });
                    if let Some(rid) = reply_to_id {
                        body["replyToId"] = json!(rid);
                    }
                    let client = reqwest::Client::new();
                    let mut req = client
                        .post(&url)
                        .header("X-Client-Platform", "desktop")
                        .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
                        .json(&body);
                    if let Some(tok) = api.access_token() {
                        req = req.bearer_auth(tok);
                    }
                    let res = match req.send().await {
                        Ok(r) if r.status().is_success() => r
                            .json::<Message>()
                            .await
                            .map_err(|e| format!("Failed to parse message: {e}")),
                        Ok(r) => Err(format!("Failed to send message ({})", r.status())),
                        Err(e) => Err(format!("Network error: {e}")),
                    };
                    let _ = tx.send((false, res)).await;
                }
            });
            cx.spawn(async move |this, cx| {
                if let Ok((was_enc, res)) = rx.recv().await {
                    let _ = this.update(cx, |view, cx| {
                        match res {
                            Ok(msg) => {
                                if was_enc || msg.is_encrypted() {
                                    view.decrypted_by_id.insert(
                                        msg.id.clone(),
                                        DecryptedMessage {
                                            text: plain_for_cache.clone(),
                                            attachments: Vec::new(),
                                            sent_at: msg.created_at.clone(),
                                            reply_to: msg.reply_to_id.clone(),
                                        },
                                    );
                                    view.decrypt_errors_by_id.remove(&msg.id);
                                }
                                let list = view
                                    .messages_by_channel
                                    .entry(msg.channel_id.clone())
                                    .or_default();
                                if !list.iter().any(|m| m.id == msg.id) {
                                    list.push(msg);
                                    view.message_scroll.scroll_to_bottom();
                                }
                            }
                            Err(e) => view.status_banner = Some(e),
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
            return;
        }

        if !attachment_ids.is_empty() {
            let api = self.api.clone();
            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                let url = format!("{}/api/channels/{channel_id}/messages", api.base_url());
                let mut body = json!({
                    "content": content,
                    "attachmentIds": attachment_ids,
                });
                if let Some(rid) = reply_to_id {
                    body["replyToId"] = json!(rid);
                }
                let client = reqwest::Client::new();
                let mut req = client
                    .post(&url)
                    .header("X-Client-Platform", "desktop")
                    .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
                    .json(&body);
                if let Some(tok) = api.access_token() {
                    req = req.bearer_auth(tok);
                }
                let res = match req.send().await {
                    Ok(r) if r.status().is_success() => r
                        .json::<Message>()
                        .await
                        .map_err(|e| format!("Failed to parse message: {e}")),
                    Ok(r) => Err(format!("Failed to send message ({})", r.status())),
                    Err(e) => Err(format!("Network error: {e}")),
                };
                let _ = tx.send(res).await;
            });
            cx.spawn(async move |this, cx| {
                if let Ok(res) = rx.recv().await {
                    let _ = this.update(cx, |view, cx| {
                        match res {
                            Ok(msg) => {
                                let list = view
                                    .messages_by_channel
                                    .entry(msg.channel_id.clone())
                                    .or_default();
                                if !list.iter().any(|m| m.id == msg.id) {
                                    list.push(msg);
                                    view.message_scroll.scroll_to_bottom();
                                }
                            }
                            Err(e) => view.status_banner = Some(e),
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
            return;
        }

        let Some(rt) = self.realtime.clone() else {
            self.status_banner = Some("Not connected to realtime server.".into());
            cx.notify();
            return;
        };

        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = rt
                .send_message(&channel_id, &content, reply_to_id.as_deref())
                .await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(msg) => {
                            let list = view
                                .messages_by_channel
                                .entry(msg.channel_id.clone())
                                .or_default();
                            if !list.iter().any(|m| m.id == msg.id) {
                                list.push(msg);
                                view.message_scroll.scroll_to_bottom();
                            }
                        }
                        Err(e) => view.status_banner = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn insert_orangcalc_result(&mut self, display_expr: &str, result: &str, cx: &mut Context<Self>) {
        let current = self.composer_input.read(cx).value().trim().to_string();
        let next = if current.ends_with('=') {
            format!("{current} {result}")
        } else {
            result.to_string()
        };
        self.dismissed_orangcalc = Some(display_expr.to_string());
        self.composer_input.update(cx, |i, cx| i.set_value(next.clone(), cx));
        if let Some(cid) = self.active_channel_id().map(str::to_string) {
            self.drafts_by_channel.insert(cid, next);
        }
        cx.notify();
    }

    fn convert_instadownload_url(&mut self, url: String, cx: &mut Context<Self>) {
        if self.instadownload_busy {
            return;
        }
        let channel_id = self.active_channel_id().map(str::to_string);
        self.instadownload_busy = true;
        self.status_banner = Some("Converting Instagram video via InstaDownload...".into());
        cx.notify();
        let api = self.api.clone();
        let raw_url = url.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .convert_instadownload(&raw_url, channel_id.as_deref())
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.instadownload_busy = false;
                    match res {
                        Ok(resp) => {
                            let cur = view.composer_input.read(cx).value().to_string();
                            if resp.converted {
                                if let Some(att) = resp.attachment {
                                    let stripped = cur.replace(&url, "").trim().to_string();
                                    view.composer_input
                                        .update(cx, |i, cx| i.set_value(stripped.clone(), cx));
                                    if let Some(cid) = view.active_channel_id().map(str::to_string)
                                    {
                                        if stripped.is_empty() {
                                            view.drafts_by_channel.remove(&cid);
                                        } else {
                                            view.drafts_by_channel.insert(cid, stripped.clone());
                                        }
                                    }
                                    let is_om = att.size >= ORANGMOVE_THRESHOLD_BYTES
                                        || att.url.contains("/orangmove/");
                                    view.pending_attachments.push(PendingAttachment {
                                        id: Some(att.id),
                                        filename: att.filename.clone(),
                                        size: att.size,
                                        url: Some(att.url),
                                        expires_at: if is_om {
                                            Some("24h temporary transfer".into())
                                        } else {
                                            None
                                        },
                                        is_orangmove: is_om,
                                    });
                                    view.dismissed_instadownload = Some(url);
                                    view.status_banner = Some(format!(
                                        "InstaDownload converted {}! Ready to send.",
                                        att.filename
                                    ));
                                    if stripped.is_empty()
                                        && matches!(view.pane, MainPane::Channel { is_dm: false, .. })
                                    {
                                        view.send_message(cx);
                                    }
                                } else {
                                    view.status_banner = Some(
                                        resp.note.unwrap_or_else(|| "Converted via InstaDownload.".into()),
                                    );
                                }
                            } else {
                                let clean = resp.clean_url.unwrap_or_else(|| url.clone());
                                let replaced = cur.replace(&url, &clean);
                                view.composer_input
                                    .update(cx, |i, cx| i.set_value(replaced.clone(), cx));
                                if let Some(cid) = view.active_channel_id().map(str::to_string) {
                                    view.drafts_by_channel.insert(cid, replaced);
                                }
                                view.dismissed_instadownload = Some(clean);
                                view.status_banner = Some(resp.note.unwrap_or_else(|| {
                                    "Tracking parameters stripped from Instagram URL.".into()
                                }));
                            }
                        }
                        Err(e) => {
                            view.status_banner = Some(format!("InstaDownload failed: {e}"));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn pick_local_attachment(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let picked = tokio::task::spawn_blocking(|| -> Option<std::path::PathBuf> {
                #[cfg(target_os = "linux")]
                {
                    if let Ok(out) = std::process::Command::new("zenity")
                        .args(["--file-selection", "--title=Attach File"])
                        .output()
                    {
                        if out.status.success() {
                            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !s.is_empty() {
                                return Some(std::path::PathBuf::from(s));
                            }
                        }
                    }
                    if let Ok(out) = std::process::Command::new("kdialog")
                        .args(["--getopenfilename", "."])
                        .output()
                    {
                        if out.status.success() {
                            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !s.is_empty() {
                                return Some(std::path::PathBuf::from(s));
                            }
                        }
                    }
                }
                None
            })
            .await
            .ok()
            .flatten();
            let _ = tx.send(picked).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some(path)) = rx.recv().await {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                let filename = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "file".into());
                let is_om = size >= ORANGMOVE_THRESHOLD_BYTES;
                let _ = this.update(cx, |view, cx| {
                    view.pending_attachments.push(PendingAttachment {
                        id: None,
                        filename: filename.clone(),
                        size,
                        url: None,
                        expires_at: if is_om {
                            Some("Expires in 24h".into())
                        } else {
                            None
                        },
                        is_orangmove: is_om,
                    });
                    if is_om {
                        view.dismissed_orangmove = None;
                    }
                    view.status_banner = Some(format!("Attached {filename} ({})", format_bytes(size)));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn add_message_as_task(&mut self, msg: &Message, cx: &mut Context<Self>) {
        let resolved = self.resolved_message_text(msg).unwrap_or_default();
        let snippet = if !resolved.trim().is_empty() {
            Self::truncate_preview(&resolved, 160)
        } else if let Some(att) = msg.attachments.first() {
            format!("Attachment: {}", att.filename)
        } else {
            return;
        };
        let (header, _) = self.current_channel_header();
        let context = format!("{} · {}", msg.author.display_name, header);
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = tokio::task::spawn_blocking(move || platform::orangtask::add_task(&snippet, &context))
                .await
                .unwrap_or_else(|e| Err(format!("OrangTask error: {e}")));
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(info) => view.status_banner = Some(info),
                        Err(err) => view.status_banner = Some(err),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn toggle_pins(&mut self, cx: &mut Context<Self>) {
        let Some(cid) = self.active_channel_id().map(str::to_string) else {
            return;
        };
        self.pins_open = !self.pins_open;
        if !self.pins_open {
            cx.notify();
            return;
        }
        self.pins_loading = true;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.list_channel_pins(&cid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.pins_loading = false;
                    match res {
                        Ok(pins) => view.pinned_messages = pins,
                        Err(e) => view.status_banner = Some(format!("Failed to load pins: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn toggle_pin_message(&mut self, channel_id: String, message_id: String, currently_pinned: bool, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let ch = channel_id.clone();
        let mid = message_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = if currently_pinned {
                api.unpin_message(&ch, &mid).await
            } else {
                api.pin_message(&ch, &mid).await
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(list) = view.messages_by_channel.get_mut(&channel_id) {
                                if let Some(m) = list.iter_mut().find(|m| m.id == message_id) {
                                    m.pinned = !currently_pinned;
                                }
                            }
                            if currently_pinned {
                                view.pinned_messages.retain(|m| m.id != message_id);
                                view.status_banner = Some("Message unpinned.".into());
                            } else {
                                view.status_banner = Some("Message pinned.".into());
                            }
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn delete_message(&mut self, channel_id: String, message_id: String, cx: &mut Context<Self>) {
        let Some(rt) = self.realtime.clone() else {
            self.status_banner = Some("Not connected to realtime server.".into());
            cx.notify();
            return;
        };
        let (tx, rx) = async_channel::bounded(1);
        let ch = channel_id.clone();
        let mid = message_id.clone();
        crate::runtime::spawn(async move {
            let res = rt.delete_message(&ch, &mid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(list) = view.messages_by_channel.get_mut(&channel_id) {
                                list.retain(|m| m.id != message_id);
                            }
                        }
                        Err(e) => view.status_banner = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn toggle_reaction(
        &mut self,
        channel_id: String,
        message_id: String,
        emoji: String,
        cx: &mut Context<Self>,
    ) {
        let Some(rt) = self.realtime.clone() else {
            self.status_banner = Some("Not connected to realtime server.".into());
            cx.notify();
            return;
        };
        let already_reacted = self
            .messages_by_channel
            .get(&channel_id)
            .and_then(|list| list.iter().find(|m| m.id == message_id))
            .is_some_and(|m| m.reactions.iter().any(|r| r.emoji == emoji && r.me));

        self.apply_reaction_event(ReactionEventPayload {
            channel_id: channel_id.clone(),
            message_id: message_id.clone(),
            emoji: emoji.clone(),
            user_id: self.user.user.id.clone(),
            added: !already_reacted,
        });
        self.quick_react_message_id = None;

        if already_reacted {
            rt.remove_reaction(&channel_id, &message_id, &emoji);
        } else {
            rt.add_reaction(&channel_id, &message_id, &emoji);
        }
        cx.notify();
    }

    fn toggle_search(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.nav, NavSection::Server(_)) {
            return;
        }
        self.search_open = !self.search_open;
        if !self.search_open {
            self.search_error = None;
        }
        cx.notify();
    }

    fn run_search(&mut self, cx: &mut Context<Self>) {
        let NavSection::Server(server_id) = &self.nav else {
            return;
        };
        let query = self.search_input.read(cx).value().trim().to_string();
        if query.is_empty() {
            return;
        }
        let channel_filter = if self.search_channel_only {
            self.active_channel_id().map(str::to_string)
        } else {
            None
        };
        self.search_loading = true;
        self.search_error = None;
        self.search_executed = true;
        cx.notify();

        let api = self.api.clone();
        let sid = server_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = match channel_filter.as_deref() {
                Some(cid) => api.search_channel_messages(&sid, cid, &query).await,
                None => api.search_messages(&sid, &query, None).await,
            };
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.search_loading = false;
                    match res {
                        Ok(page) => view.search_results = page.items,
                        Err(e) => view.search_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_add_server_modal(&mut self, tab: AddServerTab, cx: &mut Context<Self>) {
        self.modal_busy = false;
        self.modal_error = None;
        self.modal_primary_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder(
                match tab {
                    AddServerTab::Create => "Server name (e.g. Orange Club)",
                    AddServerTab::Join => "Invite code or URL (e.g. https://chat.oranges.lt/invite/abc)",
                },
                cx,
            );
        });
        self.active_modal = Some(WorkspaceModal::AddServer { tab });
        cx.notify();
    }

    fn open_create_channel_modal(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.open_create_channel_modal_kind(server_id, "text", cx);
    }

    pub(super) fn open_create_channel_modal_kind(
        &mut self,
        server_id: String,
        kind: &str,
        cx: &mut Context<Self>,
    ) {
        self.modal_busy = false;
        self.modal_error = None;
        let placeholder = if kind == "category" {
            "Category Name"
        } else {
            "channel-name"
        };
        self.modal_primary_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder(placeholder, cx);
        });
        self.modal_secondary_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder("Channel topic (optional)", cx);
        });
        self.active_modal = Some(WorkspaceModal::CreateChannel {
            server_id,
            kind: kind.to_string(),
            parent_category_id: None,
        });
        cx.notify();
    }

    fn open_create_invite_modal(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.modal_busy = false;
        self.modal_error = None;
        self.active_modal = Some(WorkspaceModal::CreateInvite {
            server_id: server_id.clone(),
            invite_url: None,
            copied: false,
        });
        self.generate_invite(server_id, cx);
    }

    fn member_role_icon(&self, server_id: &str, user_id: &str) -> Option<(String, Option<u32>)> {
        let detail = self.server_details.get(server_id)?;
        let member = detail.members.iter().find(|m| m.user.id == user_id)?;
        let mut best: Option<(i32, String, Option<u32>)> = None;
        for role in &detail.roles {
            if !member.role_ids.contains(&role.id) {
                continue;
            }
            if let Some(icon) = role.icon.as_deref().and_then(normalize_role_icon_id) {
                if best.as_ref().is_none_or(|(pos, _, _)| role.position > *pos) {
                    let col = (role.color != 0).then_some(role.color);
                    best = Some((role.position, icon, col));
                }
            }
        }
        best.map(|(_, icon, col)| (icon, col))
    }

    fn member_display_color(&self, server_id: &str, user: &User) -> Option<u32> {
        if let Some(detail) = self.server_details.get(server_id) {
            if let Some(member) = detail.members.iter().find(|m| m.user.id == user.id) {
                let mut best: Option<(i32, u32)> = None;
                for role in &detail.roles {
                    if role.color != 0 && member.role_ids.contains(&role.id) {
                        if best.as_ref().is_none_or(|(pos, _)| role.position > *pos) {
                            best = Some((role.position, role.color));
                        }
                    }
                }
                if let Some((_, color)) = best {
                    return Some(color);
                }
            }
        }
        user.name_color
    }

    fn is_server_owner(&self, server_id: &str, user_id: &str) -> bool {
        self.server_details
            .get(server_id)
            .is_some_and(|d| !d.server.owner_id.is_empty() && d.server.owner_id == user_id)
    }

    fn open_profile_popover(&mut self, user: User, server_id: Option<String>, cx: &mut Context<Self>) {
        let is_self = user.id == self.user.user.id;
        let effect = extract_profile_effect_from_css(user.profile_css.as_deref().unwrap_or_default());
        let av = user.avatar_url.clone();
        let bn = user.banner_url.clone();
        let act_imgs: Vec<String> = user
            .activities
            .iter()
            .filter_map(|a| a.image_url.clone())
            .collect();
        let uid = user.id.clone();
        self.profile_popover = Some(ProfilePopoverState {
            user,
            server_id,
            is_self,
            effect,
        });
        self.prefetch_user_media(av.as_deref(), bn.as_deref(), cx);
        for img_url in act_imgs {
            self.ensure_image_loaded(img_url, String::new(), cx);
        }
        if is_self {
            if let Some(art) = self
                .current_track
                .as_ref()
                .and_then(|tr| tr.art_url.clone())
            {
                self.ensure_image_loaded(art, String::new(), cx);
            }
        }
        cx.notify();
        if !is_self {
            let api = self.api.clone();
            let req_uid = uid.clone();
            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                let url = format!("{}/api/users/{req_uid}", api.base_url());
                let client = reqwest::Client::new();
                let mut req = client
                    .get(&url)
                    .header("X-Client-Platform", "desktop")
                    .header("X-Client-Version", env!("CARGO_PKG_VERSION"));
                if let Some(tok) = api.access_token() {
                    req = req.bearer_auth(tok);
                }
                let profile_data = if let Ok(r) = req.send().await {
                    if r.status().is_success() {
                        r.json::<serde_json::Value>().await.ok().map(|v| {
                            let css = v
                                .get("profileCss")
                                .and_then(|s| s.as_str())
                                .map(str::to_string);
                            let avatar = v
                                .get("avatarUrl")
                                .and_then(|s| s.as_str())
                                .map(str::to_string);
                            let banner = v
                                .get("bannerUrl")
                                .and_then(|s| s.as_str())
                                .map(str::to_string);
                            (css, avatar, banner)
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                let _ = tx.send(profile_data).await;
            });
            cx.spawn(async move |this, cx| {
                if let Ok(Some((css, avatar, banner))) = rx.recv().await {
                    let eff = css.as_deref().map(extract_profile_effect_from_css);
                    let _ = this.update(cx, |view, cx| {
                        let mut changed = false;
                        if let Some(pop) = &mut view.profile_popover {
                            if pop.user.id == uid {
                                if let Some(e) = eff {
                                    pop.effect = e;
                                    changed = true;
                                }
                                if avatar.is_some() {
                                    pop.user.avatar_url = avatar.clone();
                                    changed = true;
                                }
                                if banner.is_some() {
                                    pop.user.banner_url = banner.clone();
                                    changed = true;
                                }
                            }
                        }
                        view.prefetch_user_media(avatar.as_deref(), banner.as_deref(), cx);
                        if changed {
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
    }

    fn open_server_settings_modal(&mut self, server_id: String, cx: &mut Context<Self>) {
        let srv = self
            .server_details
            .get(&server_id)
            .map(|d| d.server.clone())
            .or_else(|| self.servers.iter().find(|s| s.id == server_id).cloned());
        let Some(srv) = srv else {
            return;
        };
        self.modal_busy = false;
        self.modal_error = None;
        self.modal_primary_input.update(cx, |i, cx| {
            i.set_placeholder("Server name", cx);
            i.set_value(srv.name.clone(), cx);
        });
        self.modal_secondary_input.update(cx, |i, cx| {
            i.set_placeholder("Server description (optional)", cx);
            i.set_value(srv.description.clone().unwrap_or_default(), cx);
        });
        self.server_settings_tag_input.update(cx, |i, cx| {
            i.set_value(srv.community_tag.clone().unwrap_or_default(), cx);
        });
        self.server_settings_vanity_input.update(cx, |i, cx| {
            i.clear(cx);
        });
        let first_role = self
            .server_details
            .get(&server_id)
            .and_then(|d| d.roles.iter().max_by_key(|r| r.position).cloned());
        let (
            selected_role_id,
            draft_permissions,
            draft_icon,
            draft_role_color,
            draft_role_hoist,
            draft_role_mentionable,
            first_role_name,
        ) = match first_role {
            Some(r) => (
                r.id,
                parse_permissions(&r.permissions),
                r.icon,
                r.color,
                r.hoist,
                r.mentionable,
                r.name,
            ),
            None => (String::new(), 0, None, 0, false, false, String::new()),
        };
        self.role_name_input
            .update(cx, |i, cx| i.set_value(first_role_name, cx));
        self.prefetch_user_media(srv.icon_url.as_deref(), srv.banner_url.as_deref(), cx);
        self.active_modal = Some(WorkspaceModal::ServerSettings {
            server_id: server_id.clone(),
            tab: ServerSettingsTab::Overview,
            vanity_code: srv.vanity_code.clone(),
            tag_icon: srv.community_tag_icon.unwrap_or_else(|| "star".into()),
            tag_color: srv.community_tag_color.unwrap_or(0xfacc15),
            selected_role_id,
            draft_permissions,
            draft_icon,
            draft_role_color,
            draft_role_hoist,
            draft_role_mentionable,
            invites: Vec::new(),
            bans: Vec::new(),
            expressions: None,
            permissions: if srv.owner_id == self.user.user.id {
                u64::MAX
            } else {
                0
            },
            audit_logs: Vec::new(),
            audit_filter: "all".into(),
            audit_offset: 0,
            audit_has_more: false,
            tab_loading: false,
            saved_notice: None,
        });
        cx.notify();

        let api = self.api.clone();
        let sid = server_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let url = format!("{}/api/servers/{sid}", api.base_url());
            let client = reqwest::Client::new();
            let mut req = client
                .get(&url)
                .header("X-Client-Platform", "desktop")
                .header("X-Client-Version", env!("CARGO_PKG_VERSION"));
            if let Some(tok) = api.access_token() {
                req = req.bearer_auth(tok);
            }
            let vanity = if let Ok(r) = req.send().await {
                r.json::<serde_json::Value>().await.ok().and_then(|v| {
                    v.get("server")
                        .and_then(|s| s.get("vanityCode"))
                        .or_else(|| v.get("vanityCode"))
                        .and_then(|c| c.as_str())
                        .map(str::to_string)
                })
            } else {
                None
            };
            let permissions = api.get::<serde_json::Value>(&format!("/servers/{sid}/me/permissions")).await
                .map(|v| parse_permissions(v["permissions"].as_str().unwrap_or("0")));
            let _ = tx.send((vanity, permissions)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((vanity, fetched)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::ServerSettings {
                        server_id: cur_sid,
                        vanity_code, permissions,
                        ..
                    }) = &mut view.active_modal
                    {
                        if cur_sid == &server_id {
                            if let Ok(bits) = fetched { *permissions |= bits; }
                            *vanity_code = vanity.clone();
                            view.server_settings_vanity_input.update(cx, |i, cx| {
                                i.set_value(vanity.unwrap_or_default(), cx);
                            });
                            cx.notify();
                        }
                    }
                });
            }
        })
        .detach();
    }

    fn switch_server_settings_tab(&mut self, next_tab: ServerSettingsTab, cx: &mut Context<Self>) {
        let sid = match &mut self.active_modal {
            Some(WorkspaceModal::ServerSettings {
                server_id,
                tab,
                tab_loading,
                saved_notice,
                ..
            }) => {
                *tab = next_tab;
                *saved_notice = None;
                *tab_loading = matches!(
                    next_tab,
                    ServerSettingsTab::Invites
                        | ServerSettingsTab::Bans
                        | ServerSettingsTab::AuditLog
                );
                server_id.clone()
            }
            _ => return,
        };
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        match next_tab {
            ServerSettingsTab::Invites => {
                let (tx, rx) = async_channel::bounded(1);
                let s = sid.clone();
                crate::runtime::spawn(async move {
                    let _ = tx.send(api.list_server_invites(&s).await).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            if let Some(WorkspaceModal::ServerSettings {
                                invites,
                                tab_loading, server_id, tab,
                                ..
                            }) = &mut view.active_modal
                            {
                                if *server_id != sid || *tab != next_tab { return; }
                                *tab_loading = false;
                                match res {
                                    Ok(list) => *invites = list,
                                    Err(e) => view.modal_error = Some(e.to_string()),
                                }
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            ServerSettingsTab::Bans => {
                let (tx, rx) = async_channel::bounded(1);
                let s = sid.clone();
                crate::runtime::spawn(async move {
                    let _ = tx.send(api.list_server_bans(&s).await).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            if let Some(WorkspaceModal::ServerSettings {
                                bans,
                                tab_loading, server_id, tab,
                                ..
                            }) = &mut view.active_modal
                            {
                                if *server_id != sid || *tab != next_tab { return; }
                                *tab_loading = false;
                                match res {
                                    Ok(list) => *bans = list,
                                    Err(e) => view.modal_error = Some(e.to_string()),
                                }
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            ServerSettingsTab::Emojis | ServerSettingsTab::Sounds => {
                let panel = cx.new(|cx| Expressions::new(api, &sid, next_tab, self.theme.for_settings(), cx));
                if let Some(WorkspaceModal::ServerSettings { expressions, .. }) = &mut self.active_modal {
                    *expressions = Some(panel);
                }
            }
            ServerSettingsTab::AuditLog => {
                self.load_audit_logs_page(sid, 0, cx);
            }
            _ => {}
        }
    }

    fn save_server_overview(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(WorkspaceModal::ServerSettings { server_id, .. }) = self.active_modal.clone()
        else {
            return;
        };
        let name = self.modal_primary_input.read(cx).value().trim().to_string();
        let desc = self.modal_secondary_input.read(cx).value().trim().to_string();
        let vanity = self
            .server_settings_vanity_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let is_owner = self
            .server_details
            .get(&server_id)
            .is_some_and(|d| d.server.owner_id == self.user.user.id);
        let save_vanity = is_owner && self.vanity_beta_access;
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let sid = server_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .update_server_overview(
                    &sid,
                    if name.is_empty() { None } else { Some(name.as_str()) },
                    Some(if desc.is_empty() { None } else { Some(desc.as_str()) }),
                )
                .await
                .map_err(|e| e.to_string());
            if res.is_ok() && save_vanity {
                let url = format!("{}/api/servers/{sid}", api.base_url());
                let body = json!({
                    "vanityCode": if vanity.is_empty() { serde_json::Value::Null } else { json!(vanity) }
                });
                let client = reqwest::Client::new();
                let mut req = client
                    .patch(&url)
                    .header("X-Client-Platform", "desktop")
                    .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
                    .json(&body);
                if let Some(tok) = api.access_token() {
                    req = req.bearer_auth(tok);
                }
                let _ = req.send().await;
            }
            let _ = tx.send((res, vanity)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((res, vanity)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(s) = view.servers.iter_mut().find(|s| s.id == updated.id) {
                                *s = updated.clone();
                            }
                            if let Some(d) = view.server_details.get_mut(&updated.id) {
                                d.server = updated;
                            }
                            if let Some(WorkspaceModal::ServerSettings {
                                vanity_code,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                if save_vanity {
                                    *vanity_code = (!vanity.is_empty()).then_some(vanity);
                                }
                                *saved_notice = Some("Server overview saved.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save_server_community_tag(&mut self, clear: bool, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(WorkspaceModal::ServerSettings {
            server_id,
            tag_icon,
            tag_color,
            ..
        }) = self.active_modal.clone()
        else {
            return;
        };
        let raw_tag = self
            .server_settings_tag_input
            .read(cx)
            .value()
            .trim()
            .to_uppercase();
        if !clear && (raw_tag.chars().count() < 2 || raw_tag.chars().count() > 4) {
            self.modal_error = Some("Community tag must be 2 to 4 characters.".into());
            cx.notify();
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let sid = server_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = if clear {
                api.update_server_community_tag(&sid, None, None, None).await
            } else {
                api.update_server_community_tag(
                    &sid,
                    Some(&raw_tag),
                    Some(&tag_icon),
                    Some(tag_color),
                )
                .await
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(s) = view.servers.iter_mut().find(|s| s.id == updated.id) {
                                *s = updated.clone();
                            }
                            if let Some(d) = view.server_details.get_mut(&updated.id) {
                                d.server = updated;
                            }
                            if clear {
                                view.server_settings_tag_input.update(cx, |i, cx| i.clear(cx));
                            }
                            if let Some(WorkspaceModal::ServerSettings { saved_notice, .. }) =
                                &mut view.active_modal
                            {
                                *saved_notice = Some(if clear {
                                    "Community tag cleared.".into()
                                } else {
                                    "Community tag updated.".into()
                                });
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn create_invite_in_settings(&mut self, server_id: String, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.create_server_invite(&server_id, Some(604_800), None).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(inv) => {
                            if let Some(WorkspaceModal::ServerSettings {
                                invites,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                invites.insert(0, inv);
                                *saved_notice = Some("Invite created.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn delete_invite_in_settings(&mut self, server_id: String, code: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let c = code.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.delete_server_invite(&server_id, &c).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(WorkspaceModal::ServerSettings {
                                invites,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                invites.retain(|i| i.code != code);
                                *saved_notice = Some("Invite revoked.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn unban_in_settings(&mut self, server_id: String, user_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let uid = user_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.unban_member(&server_id, &uid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(WorkspaceModal::ServerSettings {
                                bans,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                bans.retain(|b| b.user.id != user_id);
                                *saved_notice = Some("User unbanned.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_community_tag_modal(&mut self, tag: CommunityTag, cx: &mut Context<Self>) {
        let server_id = tag.server_id.clone();
        self.modal_busy = false;
        self.modal_error = None;
        self.active_modal = Some(WorkspaceModal::CommunityTag {
            tag,
            preview: None,
            loading: true,
            joining: false,
        });
        cx.notify();

        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.get_community_tag(&server_id).await;
            let _ = tx.send((server_id, res)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((sid, res)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::CommunityTag {
                        tag,
                        preview,
                        loading,
                        ..
                    }) = &mut view.active_modal
                    {
                        if tag.server_id == sid {
                            *loading = false;
                            match res {
                                Ok(p) => *preview = Some(p),
                                Err(e) => view.modal_error = Some(e.to_string()),
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn join_community_tag_server(&mut self, server_id: String, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        if let Some(WorkspaceModal::CommunityTag { joining, .. }) = &mut self.active_modal {
            *joining = true;
        }
        cx.notify();

        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.join_community_tag(&server_id).await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(srv) => {
                            let sid = srv.id.clone();
                            if !view.servers.iter().any(|s| s.id == sid) {
                                view.servers.push(srv);
                            }
                            view.active_modal = None;
                            view.select_server(sid, cx);
                        }
                        Err(e) => {
                            if let Some(WorkspaceModal::CommunityTag { joining, .. }) =
                                &mut view.active_modal
                            {
                                *joining = false;
                            }
                            view.modal_error = Some(e.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_role_settings_modal(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.modal_busy = false;
        self.modal_error = None;
        let first_role = self.server_details.get(&server_id).and_then(|d| {
            d.roles
                .iter()
                .max_by_key(|r| r.position)
                .cloned()
        });
        let Some(role) = first_role else {
            self.status_banner = Some("No roles loaded for this server yet.".into());
            cx.notify();
            return;
        };
        let draft_permissions = parse_permissions(&role.permissions);
        self.active_modal = Some(WorkspaceModal::RoleSettings {
            server_id,
            selected_role_id: role.id,
            draft_permissions,
            draft_icon: role.icon,
            saved_notice: None,
        });
        cx.notify();
    }

    fn select_role_in_modal(&mut self, server_id: &str, role_id: String, cx: &mut Context<Self>) {
        let Some(role) = self
            .server_details
            .get(server_id)
            .and_then(|d| d.roles.iter().find(|r| r.id == role_id).cloned())
        else {
            return;
        };
        self.modal_error = None;
        self.active_modal = Some(WorkspaceModal::RoleSettings {
            server_id: server_id.to_string(),
            selected_role_id: role.id,
            draft_permissions: parse_permissions(&role.permissions),
            draft_icon: role.icon,
            saved_notice: None,
        });
        cx.notify();
    }

    fn save_role_settings(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(WorkspaceModal::RoleSettings {
            server_id,
            selected_role_id,
            draft_permissions,
            draft_icon,
            ..
        }) = self.active_modal.clone()
        else {
            return;
        };
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();

        let api = self.api.clone();
        let perms_str = draft_permissions.to_string();
        let sid = server_id.clone();
        let rid = selected_role_id.clone();
        let icon_owned = draft_icon.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .update_role(&sid, &rid, Some(&perms_str), Some(icon_owned.as_deref()))
                .await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(detail) = view.server_details.get_mut(&server_id) {
                                if let Some(existing) =
                                    detail.roles.iter_mut().find(|r| r.id == updated.id)
                                {
                                    *existing = updated.clone();
                                }
                            }
                            if let Some(WorkspaceModal::RoleSettings {
                                draft_permissions,
                                draft_icon,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                *draft_permissions = parse_permissions(&updated.permissions);
                                *draft_icon = updated.icon;
                                *saved_notice = Some("Role updated.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_channel_permissions_modal(
        &mut self,
        server_id: String,
        channel_id: String,
        channel_name: String,
        cx: &mut Context<Self>,
    ) {
        self.modal_busy = false;
        self.modal_error = None;
        let first_role_id = self
            .server_details
            .get(&server_id)
            .and_then(|d| d.roles.iter().max_by_key(|r| r.position))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        if first_role_id.is_empty() {
            self.status_banner = Some("No roles loaded for this server yet.".into());
            cx.notify();
            return;
        }
        self.active_modal = Some(WorkspaceModal::ChannelPermissions {
            server_id,
            channel_id: channel_id.clone(),
            channel_name,
            selected_role_id: first_role_id,
            overwrites: Vec::new(),
            draft_allow: 0,
            draft_deny: 0,
            loading: true,
            saved_notice: None,
        });
        cx.notify();

        let api = self.api.clone();
        let cid = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.list_channel_permissions(&cid).await;
            let _ = tx.send((cid, res)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((cid, res)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::ChannelPermissions {
                        channel_id,
                        selected_role_id,
                        overwrites,
                        draft_allow,
                        draft_deny,
                        loading,
                        ..
                    }) = &mut view.active_modal
                    {
                        if *channel_id == cid {
                            *loading = false;
                            match res {
                                Ok(list) => {
                                    if let Some(ow) =
                                        list.iter().find(|o| o.target_id == *selected_role_id)
                                    {
                                        *draft_allow = parse_permissions(&ow.allow);
                                        *draft_deny = parse_permissions(&ow.deny);
                                    }
                                    *overwrites = list;
                                }
                                Err(e) => view.modal_error = Some(e.to_string()),
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save_channel_permissions(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(WorkspaceModal::ChannelPermissions {
            channel_id,
            selected_role_id,
            draft_allow,
            draft_deny,
            ..
        }) = self.active_modal.clone()
        else {
            return;
        };
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();

        let api = self.api.clone();
        let allow_str = draft_allow.to_string();
        let deny_str = draft_deny.to_string();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .put_channel_permission(&channel_id, &selected_role_id, "role", &allow_str, &deny_str)
                .await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(ow) => {
                            if let Some(WorkspaceModal::ChannelPermissions {
                                overwrites,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                if let Some(existing) =
                                    overwrites.iter_mut().find(|o| o.target_id == ow.target_id)
                                {
                                    *existing = ow;
                                } else {
                                    overwrites.push(ow);
                                }
                                *saved_notice = Some("Channel permissions saved.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn generate_invite(&mut self, server_id: String, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();

        let api = self.api.clone();
        let base_url = api.base_url();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.create_invite(&server_id, Some(604_800), None).await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(inv) => {
                            let url = format!("{base_url}/invite/{}", inv.code);
                            if let Some(WorkspaceModal::CreateInvite {
                                invite_url, copied, ..
                            }) = &mut view.active_modal
                            {
                                *invite_url = Some(url);
                                *copied = false;
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy && matches!(self.active_modal, Some(WorkspaceModal::LeaveGroup(_) | WorkspaceModal::ConversationDetails(_) | WorkspaceModal::NewDm { .. })) { return; }
        self.pending_enrolment = None;
        self.active_modal = None;
        self.modal_busy = false;
        self.modal_error = None;
        cx.notify();
    }

    fn submit_modal(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(modal) = self.active_modal.clone() else {
            return;
        };
        match modal {
            WorkspaceModal::AddServer {
                tab: AddServerTab::Create,
            } => {
                let name = self.modal_primary_input.read(cx).value().trim().to_string();
                if name.is_empty() {
                    self.modal_error = Some("Enter a server name.".into());
                    cx.notify();
                    return;
                }
                self.modal_busy = true;
                self.modal_error = None;
                cx.notify();

                let api = self.api.clone();
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api.create_server(&name).await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.modal_busy = false;
                            match res {
                                Ok(srv) => {
                                    let sid = srv.id.clone();
                                    if !view.servers.iter().any(|s| s.id == sid) {
                                        view.servers.push(srv);
                                    }
                                    view.active_modal = None;
                                    view.select_server(sid, cx);
                                }
                                Err(e) => view.modal_error = Some(e.to_string()),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            WorkspaceModal::AddServer {
                tab: AddServerTab::Join,
            } => {
                let code = self.modal_primary_input.read(cx).value().trim().to_string();
                if code.is_empty() {
                    self.modal_error = Some("Enter an invite code or URL.".into());
                    cx.notify();
                    return;
                }
                self.modal_busy = true;
                self.modal_error = None;
                cx.notify();

                let api = self.api.clone();
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api.join_invite(&code).await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.modal_busy = false;
                            match res {
                                Ok(srv) => {
                                    let sid = srv.id.clone();
                                    if !view.servers.iter().any(|s| s.id == sid) {
                                        view.servers.push(srv);
                                    }
                                    view.active_modal = None;
                                    view.select_server(sid, cx);
                                }
                                Err(e) => view.modal_error = Some(e.to_string()),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            WorkspaceModal::CreateChannel {
                server_id,
                kind,
                parent_category_id,
            } => {
                let name = self.modal_primary_input.read(cx).value().trim().to_string();
                let topic = self
                    .modal_secondary_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                if name.is_empty() {
                    self.modal_error = Some(if kind == "category" {
                        "Enter a category name.".into()
                    } else {
                        "Enter a channel name.".into()
                    });
                    cx.notify();
                    return;
                }
                self.modal_busy = true;
                self.modal_error = None;
                cx.notify();

                let api = self.api.clone();
                let sid = server_id.clone();
                let parent_opt = if kind == "category" {
                    None
                } else {
                    parent_category_id
                };
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api
                        .create_channel_with_parent(
                            &sid,
                            &name,
                            &kind,
                            if kind == "category" || topic.is_empty() {
                                None
                            } else {
                                Some(&topic)
                            },
                            parent_opt.as_deref(),
                        )
                        .await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.modal_busy = false;
                            match res {
                                Ok(ch) => {
                                    let ch_id = ch.id.clone();
                                    let is_text = ch.kind == "text";
                                    if let Some(detail) = view.server_details.get_mut(&server_id) {
                                        if !detail.channels.iter().any(|c| c.id == ch.id) {
                                            detail.channels.push(ch);
                                        }
                                    }
                                    view.active_modal = None;
                                    if is_text {
                                        view.select_channel(ch_id, false, cx);
                                    }
                                }
                                Err(e) => view.modal_error = Some(e.to_string()),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            WorkspaceModal::EditChannel {
                server_id,
                channel_id,
            } => {
                let name = self.modal_primary_input.read(cx).value().trim().to_string();
                let topic = self
                    .modal_secondary_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                if name.is_empty() {
                    self.modal_error = Some("Enter a channel name.".into());
                    cx.notify();
                    return;
                }
                self.modal_busy = true;
                self.modal_error = None;
                cx.notify();
                let api = self.api.clone();
                let cid = channel_id.clone();
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api.update_channel(&cid, Some(&name), Some(&topic)).await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.modal_busy = false;
                            match res {
                                Ok(updated) => {
                                    if let Some(detail) = view.server_details.get_mut(&server_id) {
                                        if let Some(ch) =
                                            detail.channels.iter_mut().find(|c| c.id == updated.id)
                                        {
                                            *ch = updated;
                                        }
                                    }
                                    view.active_modal = None;
                                    view.status_banner = Some("Channel updated.".into());
                                }
                                Err(e) => view.modal_error = Some(e.to_string()),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            WorkspaceModal::QuickSwitcher => {
                self.close_modal(cx);
            }
            WorkspaceModal::LinkDevice { .. } => {
                self.submit_link_device(cx);
            }
            WorkspaceModal::NewDm { .. } => self.submit_new_dm(cx),
            WorkspaceModal::LeaveGroup(cid) => self.leave_group_dm(cid, cx),
            WorkspaceModal::ConversationDetails(_) | WorkspaceModal::SafetyNumber { .. }
            | WorkspaceModal::CreateInvite { .. }
            | WorkspaceModal::CommunityTag { .. }
            | WorkspaceModal::RoleSettings { .. }
            | WorkspaceModal::ChannelPermissions { .. }
            | WorkspaceModal::ServerSettings { .. } => {
                self.close_modal(cx);
            }
        }
    }


    fn send_friend_request(&mut self, cx: &mut Context<Self>) {
        let username = self.add_friend_input.read(cx).value().trim().to_string();
        if username.is_empty() {
            return;
        }
        self.add_friend_input.update(cx, |i, cx| i.clear(cx));
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.send_friend_request(&username).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(_) => {
                            view.status_banner = Some("Friend request sent.".into());
                            view.load_initial_data(cx);
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn accept_friend_request(&mut self, id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.accept_friend_request(&id).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(_) => view.load_initial_data(cx),
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn remove_friend_request(&mut self, id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.remove_friend_request(&id).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => view.load_initial_data(cx),
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn remove_friend(&mut self, user_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.remove_friend(&user_id).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => view.load_initial_data(cx),
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_dm_with_user(&mut self, user_id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.create_dm(&[user_id]).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(conv) => {
                            let id = conv.id.clone();
                            let self_id = view.user.user.id.clone();
                            for p in &conv.participants {
                                if p.id != self_id {
                                    view.prefetch_user_media(p.avatar_url.as_deref(), None, cx);
                                }
                            }
                            if !view.conversations.iter().any(|c| c.id == conv.id) {
                                view.conversations.insert(0, conv);
                            }
                            view.nav = NavSection::Home;
                            view.select_channel(id, true, cx);
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn server_has_unreads(&self, server_id: &str) -> bool {
        if self
            .unreads_by_channel
            .values()
            .any(|u| u.server_id.as_deref() == Some(server_id))
        {
            return true;
        }
        if let Some(detail) = self.server_details.get(server_id) {
            return detail
                .channels
                .iter()
                .any(|c| self.unreads_by_channel.contains_key(&c.id));
        }
        false
    }

    fn active_typing_label(&self, channel_id: &str) -> Option<String> {
        let now = Instant::now();
        let active: Vec<(&str, Option<&str>)> = self
            .typing_by_channel
            .get(channel_id)?
            .values()
            .filter(|(_, _, exp)| *exp > now)
            .map(|(name, text, _)| {
                let phrase = text
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                (name.as_str(), phrase)
            })
            .collect();
        if active.is_empty() {
            return None;
        }
        let mut groups: Vec<(Option<&str>, Vec<&str>)> = Vec::new();
        for (name, phrase) in active {
            if let Some((_, names)) = groups.iter_mut().find(|(p, _)| *p == phrase) {
                names.push(name);
            } else {
                groups.push((phrase, vec![name]));
            }
        }
        let parts: Vec<String> = groups
            .into_iter()
            .map(|(phrase, names)| {
                let subject = match names.len() {
                    1 => names[0].to_string(),
                    2 => format!("{} and {}", names[0], names[1]),
                    _ => format!("{}, {} and {} others", names[0], names[1], names.len() - 2),
                };
                match phrase {
                    Some(custom) => format!("{subject} {custom}..."),
                    None if names.len() == 1 => format!("{subject} is typing..."),
                    None => format!("{subject} are typing..."),
                }
            })
            .collect();
        Some(parts.join(" · "))
    }

    fn current_channel_header(&self) -> (String, Option<String>) {
        match &self.pane {
            MainPane::Friends => ("Friends".into(), None),
            MainPane::Channel { id, is_dm: true } => {
                let title = self
                    .conversations
                    .iter()
                    .find(|c| &c.id == id)
                    .map(|c| c.display_title(&self.user.user.id))
                    .unwrap_or_else(|| "Direct Message".into());
                (title, None)
            }
            MainPane::Channel { id, is_dm: false } => {
                if let NavSection::Server(sid) = &self.nav {
                    if let Some(detail) = self.server_details.get(sid) {
                        if let Some(ch) = detail.channels.iter().find(|c| &c.id == id) {
                            let name = ch.name.clone().unwrap_or_else(|| "channel".into());
                            return (name, ch.topic.clone());
                        }
                    }
                }
                ("channel".into(), None)
            }
        }
    }

    fn format_keystroke(ks: &gpui::Keystroke) -> Option<String> {
        let key = ks.key.trim().to_ascii_lowercase();
        if key.is_empty()
            || matches!(
                key.as_str(),
                "control"
                    | "shift"
                    | "alt"
                    | "platform"
                    | "meta"
                    | "super"
                    | "command"
                    | "function"
            )
        {
            return None;
        }
        let mut parts: Vec<&str> = Vec::new();
        if ks.modifiers.control || ks.modifiers.platform {
            parts.push("ctrl");
        }
        if ks.modifiers.shift {
            parts.push("shift");
        }
        if ks.modifiers.alt {
            parts.push("alt");
        }
        let normalized = if key == " " {
            "space".to_string()
        } else {
            key
        };
        if parts.is_empty() {
            Some(normalized)
        } else {
            parts.push(&normalized);
            Some(parts.join("-"))
        }
    }

    fn keybind_matches(&self, action: &str, combo: &str) -> bool {
        self.config
            .keybinds
            .get(action)
            .map(|s| s.eq_ignore_ascii_case(combo))
            .unwrap_or(false)
    }

    fn open_quick_switcher_modal(&mut self, cx: &mut Context<Self>) {
        self.modal_busy = false;
        self.modal_error = None;
        self.server_dropdown_open = false;
        self.context_menu = None;
        self.picker_open = None;
        self.modal_primary_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder("Jump to channel, server, or DM...", cx);
        });
        self.active_modal = Some(WorkspaceModal::QuickSwitcher);
        cx.notify();
    }

    fn on_root_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(combo) = Self::format_keystroke(&event.keystroke) else {
            return;
        };

        if combo == "escape" || self.keybind_matches("close_overlay", &combo) {
            if self.context_menu.take().is_some() {
                cx.notify();
            } else if self.picker_open.take().is_some() {
                cx.notify();
            } else if self.server_dropdown_open {
                self.server_dropdown_open = false;
                cx.notify();
            } else if self.profile_popover.take().is_some() {
                cx.notify();
            } else if self.active_modal.is_some() {
                self.close_modal(cx);
            } else if self.pins_open {
                self.pins_open = false;
                cx.notify();
            } else if self.search_open {
                self.search_open = false;
                cx.notify();
            }
            return;
        }

        if self.keybind_matches("quick_switcher", &combo) {
            self.open_quick_switcher_modal(cx);
        } else if self.keybind_matches("search", &combo) {
            self.toggle_search(cx);
        } else if self.keybind_matches("toggle_mute", &combo) {
            self.mic_muted = !self.mic_muted;
            self.sync_call_voice_state(cx);
        } else if self.keybind_matches("toggle_deafen", &combo) {
            self.deafened = !self.deafened;
            self.sync_call_voice_state(cx);
        } else if self.keybind_matches("toggle_members", &combo) {
            self.show_members = !self.show_members;
            cx.notify();
        } else if self.keybind_matches("open_settings", &combo) {
            cx.emit(WorkspaceEvent::OpenSettings);
        }
    }

    fn initials(name: &str) -> String {
        name.split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    }

    fn truncate_preview(s: &str, max_chars: usize) -> String {
        let mut out: String = s.chars().take(max_chars).collect();
        if s.chars().count() > max_chars {
            out.push('…');
        }
        out
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let is_home = self.nav == NavSection::Home;
        let active_server_id = match &self.nav {
            NavSection::Server(id) => Some(id.clone()),
            NavSection::Home => None,
        };

        let active_group_dm = match &self.pane {
            MainPane::Channel { id, is_dm: true } => self
                .conversations
                .iter()
                .find(|c| &c.id == id && c.kind == "group_dm")
                .cloned(),
            _ => None,
        };

        div()
            .relative()
            .size_full()
            .track_focus(&self.focus_handle)
            .font_family("Adwaita Sans")
            .bg(t.surface_1)
            .text_color(t.ink)
            .flex()
            .on_key_down(cx.listener(Self::on_root_key_down))
            // server rail
            .child(
                div()
                    .w(px(72.0))
                    .h_full()
                    .bg(t.surface_0)
                    .border_r_1()
                    .border_color(t.border)
                    .py(px(12.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(is_home, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .w(px(3.0))
                                        .h(px(32.0))
                                        
                                        .bg(t.ink),
                                )
                            })
                            .child(
                                div()
                                    .size(px(48.0))
                                    
                                    .bg(t.surface_0)
                                    .hover(|s| s.bg(t.surface_3))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.nav = NavSection::Home;
                                            this.pane = MainPane::Friends;
                                            this.search_open = false;
                                            cx.notify();
                                        }),
                                    )
                                    .child(assets::app_logo(44.0)),
                            ),
                    )
                    .child(div().w(px(32.0)).h(px(1.0)).bg(t.border))
                    .children(self.servers.iter().map(|srv| {
                        let sid = srv.id.clone();
                        let active = active_server_id.as_deref() == Some(srv.id.as_str());
                        let has_unread = self.server_has_unreads(&srv.id);
                        div()
                            .relative()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(active || has_unread, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .w(px(3.0))
                                        .h(px(if active { 32.0 } else { 10.0 }))
                                        
                                        .bg(t.ink),
                                )
                            })
                            .child({
                                let srv_img = self.cached_image(srv.icon_url.as_deref());
                                div()
                                    .size(px(48.0))
                                    .overflow_hidden()
                                    .bg(if active { t.primary } else { t.surface_3 })
                                    .hover(|s| s.bg(if active { t.primary } else { t.surface_4 }))
                                    .text_color(if active { t.ink_on_primary } else { t.ink })
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_xs()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.select_server(sid.clone(), cx);
                                        }),
                                    )
                                    .child(if let Some(img_arc) = srv_img {
                                        img(img_arc)
                                            .size(px(48.0))
                                            .object_fit(gpui::ObjectFit::Cover)
                                            .into_any_element()
                                    } else {
                                        div().child(Self::initials(&srv.name)).into_any_element()
                                    })
                            })
                    }))
                    .child(
                        div()
                            .size(px(48.0))
                            
                            .bg(t.surface_2)
                            .border_1()
                            .border_color(t.border_strong)
                            .hover(|s| s.bg(t.surface_3))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.open_add_server_modal(AddServerTab::Create, cx);
                                }),
                            )
                            .child(assets::icon("plus", 18.0, t.ink.into())),
                    ),
            )
            // channel sidebar
            .child(
                div()
                    .w(px(264.0)).flex_shrink_0()
                    .h_full()
                    .bg(t.surface_1)
                    .border_r_1()
                    .border_color(t.border)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(48.0))
                            .px(px(12.0))
                            .border_b_1()
                            .border_color(t.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .px(px(4.0))
                                    .py(px(4.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_sm()
                                    .text_color(t.ink)
                                    .when(active_server_id.is_some(), |el| {
                                        el.cursor_pointer()
                                            .hover(|s| s.bg(t.surface_2))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.context_menu = None;
                                                    this.server_dropdown_open =
                                                        !this.server_dropdown_open;
                                                    cx.notify();
                                                }),
                                            )
                                    })
                                    .child(match &active_server_id {
                                        None => "Direct Messages".to_string(),
                                        Some(sid) => self
                                            .servers
                                            .iter()
                                            .find(|s| &s.id == sid)
                                            .map(|s| Self::truncate_preview(&s.name, 14))
                                            .unwrap_or_else(|| "Server".into()),
                                    })
                                    .when(active_server_id.is_some(), |el| {
                                        el.child(assets::icon(
                                            "chevron-down",
                                            13.0,
                                            t.ink_muted.into(),
                                        ))
                                    }),
                            )
                            .when_some(active_server_id.clone(), |el, sid| {
                                let sid_cfg = sid.clone();
                                let sid_roles = sid.clone();
                                let sid_inv = sid.clone();
                                let sid_ch = sid;
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .size(px(24.0))
                                                
                                                .hover(|s| s.bg(t.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_server_settings_modal(
                                                            sid_cfg.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "settings",
                                                    13.0,
                                                    t.ink_secondary.into(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .size(px(24.0))
                                                
                                                .hover(|s| s.bg(t.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_role_settings_modal(
                                                            sid_roles.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "shield",
                                                    13.0,
                                                    t.ink_secondary.into(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .size(px(24.0))
                                                
                                                .hover(|s| s.bg(t.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_create_invite_modal(
                                                            sid_inv.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "user-plus",
                                                    13.0,
                                                    t.ink_secondary.into(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .size(px(24.0))
                                                
                                                .hover(|s| s.bg(t.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_create_channel_modal(
                                                            sid_ch.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(assets::icon("plus", 14.0, t.ink.into())),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("sidebar-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .when(is_home, |el| {
                                let friends_active = self.pane == MainPane::Friends;
                                let incoming_count = self.friend_requests.incoming.len();
                                el.child(
                                    div()
                                        .px(px(10.0))
                                        .py(px(7.0))
                                        .text_sm()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .bg(if friends_active {
                                            t.surface_3
                                        } else {
                                            t.surface_1
                                        })
                                        .hover(|s| s.bg(t.surface_2))
                                        .text_color(if friends_active {
                                            t.ink
                                        } else {
                                            t.ink_secondary
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.pane = MainPane::Friends;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(assets::icon(
                                                    "users",
                                                    15.0,
                                                    if friends_active {
                                                        t.ink.into()
                                                    } else {
                                                        t.ink_muted.into()
                                                    },
                                                ))
                                                .child("Friends"),
                                        )
                                        .when(incoming_count > 0, |row| {
                                            row.child(
                                                div()
                                                    .px(px(6.0))
                                                    .py(px(1.0))
                                                    .bg(t.danger)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.ink_on_primary)
                                                    .child(if incoming_count > 99 {
                                                        "99+".to_string()
                                                    } else {
                                                        incoming_count.to_string()
                                                    }),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .px(px(10.0))
                                        .pt(px(12.0))
                                        .pb(px(4.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("CONVERSATIONS"),
                                        )
                                        .child(div().flex_1())
                                        .child(
                                            div()
                                                .size(px(20.0))
                                                .hover(|s| s.bg(t.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.open_new_dm_modal(true, None, cx);
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "users",
                                                    13.0,
                                                    t.ink_muted.into(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .size(px(20.0))
                                                .hover(|s| s.bg(t.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.open_new_dm_modal(false, None, cx);
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "plus",
                                                    13.0,
                                                    t.ink_muted.into(),
                                                )),
                                        ),
                                )
                                .children(self.conversations.iter().map(|conv| {
                                    let cid = conv.id.clone();
                                    let cid_ctx = conv.id.clone();
                                    let active = matches!(&self.pane, MainPane::Channel { id, .. } if id == &conv.id);
                                    let title = conv.display_title(&self.user.user.id);
                                    let peer = conv
                                        .participants
                                        .iter()
                                        .find(|u| u.id != self.user.user.id);
                                    let peer_ctx = peer.cloned();
                                    let peer_status = peer
                                        .map(|u| u.status.clone())
                                        .unwrap_or_else(|| "offline".into());
                                    let group = conv.kind == "group_dm";
                                    let peer_avatar = if group {conv.icon_url.as_deref()} else {peer.and_then(|u| u.avatar_url.as_deref())};
                                    let preview = self.active_typing_label(&conv.id).or_else(|| conv.latest_message.as_ref().map(|msg|
                                        self.resolved_message_text(msg).filter(|s| !s.is_empty()).unwrap_or_else(|| if msg.is_encrypted() { "Encrypted message".into() } else { "Attachment".into() })))
                                        .unwrap_or_else(|| if group { format!("{} members", conv.participants.len()) } else { "Direct message".into() });
                                    let unread = self.unreads_by_channel.get(&conv.id).cloned();
                                    let has_unread = unread.is_some();
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .text_sm()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.0))
                                        .bg(if active { t.surface_3 } else { t.surface_1 })
                                        .hover(|s| s.bg(if active { t.surface_3 } else { t.surface_2 }))
                                        .text_color(if active || has_unread {
                                            t.ink
                                        } else {
                                            t.ink_secondary
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.select_channel(cid.clone(), true, cx);
                                            }),
                                        )
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                                if group {
                                                    this.modal_error = None;
                                                    this.active_modal = Some(
                                                        WorkspaceModal::ConversationDetails(
                                                            cid_ctx.clone(),
                                                        ),
                                                    );
                                                    cx.notify();
                                                } else if let Some(u) = peer_ctx.clone() {
                                                    this.open_context_menu(
                                                        ev.position,
                                                        menus::ContextMenuTarget::User {
                                                            user: u,
                                                            server_id: None,
                                                        },
                                                        cx,
                                                    );
                                                }
                                            }),
                                        )
                                        .child(
                                            div().min_w_0().flex_1()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .relative()
                                                        .size(px(30.0))
                                                        .flex_shrink_0()
                                                        .when(group && peer_avatar.is_none(), |el|el.flex().items_center().justify_center().rounded_full().bg(t.surface_3).child(assets::icon("users",18.,t.ink_secondary.into())))
                                                        .when(!group || peer_avatar.is_some(), |el| el.child(self.render_avatar_img(
                                                            peer_avatar,
                                                            &title,
                                                            30.0,
                                                            t,
                                                        )))
                                                        .when(!group, |el| el.child(
                                                            div()
                                                                .absolute()
                                                                .bottom(px(-1.0))
                                                                .right(px(-1.0))
                                                                .size(px(9.0))
                                                                .bg(t.status_color(&peer_status))
                                                                .border_2()
                                                                .border_color(t.surface_1),
                                                        )),
                                                )
                                                .child(div().min_w_0().flex_1().flex().flex_col()
                                                    .child(div().truncate().text_sm().child(title))
                                                    .child(div().truncate().text_xs().text_color(t.ink_muted).child(preview)))
                                        )
                                        .when_some(unread, |row, u| {
                                            row.child(Self::unread_badge(&u, t))
                                        })
                                }))
                            })
                            .when_some(active_server_id.clone(), |el, sid| {
                                let channels: Vec<Channel> = self
                                    .server_details
                                    .get(&sid)
                                    .map(|d| d.channels.clone())
                                    .unwrap_or_default();
                                el.children(channels.into_iter().map(|ch| {
                                    let cid = ch.id.clone();
                                    let sid_ctx = sid.clone();
                                    let cid_ctx = ch.id.clone();
                                    let name = ch.name.unwrap_or_else(|| "unnamed".into());
                                    let name_ctx = name.clone();
                                    let topic_ctx = ch.topic.clone();
                                    if ch.kind == "category" {
                                        return div()
                                            .px(px(8.0))
                                            .pt(px(12.0))
                                            .pb(px(3.0))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink_muted)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Right,
                                                cx.listener(
                                                    move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                                        this.open_context_menu(
                                                            ev.position,
                                                            menus::ContextMenuTarget::Channel {
                                                                server_id: sid_ctx.clone(),
                                                                channel_id: cid_ctx.clone(),
                                                                channel_name: name_ctx.clone(),
                                                                topic: topic_ctx.clone(),
                                                                is_category: true,
                                                            },
                                                            cx,
                                                        );
                                                    },
                                                ),
                                            )
                                            .child(name.to_uppercase())
                                            .into_any_element();
                                    }
                                    let is_voice = ch.kind == "voice";
                                    let in_this_voice = is_voice
                                        && self.call_engine.active_channel_id()
                                            == Some(cid.as_str());
                                    let active = in_this_voice
                                        || matches!(&self.pane, MainPane::Channel { id, .. } if id == &cid);
                                    let unread = self.unreads_by_channel.get(&cid).cloned();
                                    let has_unread = unread.is_some();
                                    let icon_name = if is_voice { "volume-2" } else { "hash" };
                                    let name_join = name.clone();
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .text_sm()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .bg(if active { t.surface_3 } else { t.surface_1 })
                                        .hover(|s| s.bg(if active { t.surface_3 } else { t.surface_2 }))
                                        .text_color(if in_this_voice {
                                            t.success
                                        } else if active || has_unread {
                                            t.ink
                                        } else {
                                            t.ink_secondary
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                if is_voice {
                                                    let start_vid = this.config.join_with_video;
                                                    this.join_voice_channel(
                                                        cid.clone(),
                                                        name_join.clone(),
                                                        false,
                                                        start_vid,
                                                        cx,
                                                    );
                                                } else {
                                                    this.select_channel(cid.clone(), false, cx);
                                                }
                                            }),
                                        )
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(
                                                move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                                    this.open_context_menu(
                                                        ev.position,
                                                        menus::ContextMenuTarget::Channel {
                                                            server_id: sid_ctx.clone(),
                                                            channel_id: cid_ctx.clone(),
                                                            channel_name: name_ctx.clone(),
                                                            topic: topic_ctx.clone(),
                                                            is_category: false,
                                                        },
                                                        cx,
                                                    );
                                                },
                                            ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(7.0))
                                                .child(assets::icon(
                                                    icon_name,
                                                    14.0,
                                                    if in_this_voice {
                                                        t.success.into()
                                                    } else if active {
                                                        t.ink.into()
                                                    } else {
                                                        t.ink_muted.into()
                                                    },
                                                ))
                                                .child(Self::truncate_preview(&name, 20)),
                                        )
                                        .when_some(unread, |row, u| {
                                            row.child(Self::unread_badge(&u, t))
                                        })
                                        .into_any_element()
                                }))
                            }),
                    )
                    .when_some(
                        self.config
                            .orangplayer_presence
                            .then(|| self.current_track.clone())
                            .flatten(),
                        |el, track| {
                            let art_img = self.cached_image(track.art_url.as_deref());
                            let listen_url = menus::activity_open_url(
                                true,
                                track.url.as_deref(),
                                &track.title,
                                Some(&track.artist),
                            );
                            let artist_line = if track.artist.trim().is_empty() {
                                track.app_name.clone()
                            } else {
                                Self::truncate_preview(&track.artist, 20)
                            };
                            el.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(8.0))
                                    .border_t_1()
                                    .border_color(t.border)
                                    .bg(t.surface_1)
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .size(px(36.0))
                                                    .flex_shrink_0()
                                                    .bg(t.surface_3)
                                                    .border_1()
                                                    .border_color(t.border)
                                                    .overflow_hidden()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(if let Some(img_arc) = art_img {
                                                        img(img_arc)
                                                            .size(px(36.0))
                                                            .object_fit(gpui::ObjectFit::Cover)
                                                            .into_any_element()
                                                    } else {
                                                        assets::icon(
                                                            "music",
                                                            16.0,
                                                            t.ink_muted.into(),
                                                        )
                                                        .into_any_element()
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(1.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(t.ink)
                                                            .truncate()
                                                            .child(Self::truncate_preview(
                                                                &track.title,
                                                                22,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .truncate()
                                                            .child(artist_line),
                                                    ),
                                            ),
                                    )
                                    .when_some(listen_url, |card, url| {
                                        card.child(
                                            div()
                                                .px(px(8.0))
                                                .py(px(4.0))
                                                .bg(t.surface_3)
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .hover(|s| s.bg(t.surface_4))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(5.0))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(t.ink)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        if let Err(e) =
                                                            platform::open_external_url(&url)
                                                        {
                                                            this.status_banner = Some(e);
                                                            cx.notify();
                                                        }
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "music",
                                                    11.0,
                                                    t.primary.into(),
                                                ))
                                                .child("Listen Along"),
                                        )
                                    }),
                            )
                        },
                    )
                    // user footer
                    .child({
                        let self_user_for_pop = self.user.user.clone();
                        let pop_sid = active_server_id.clone();
                        let mic_icon = if self.mic_muted { "mic-off" } else { "mic" };
                        let hp_icon = if self.deafened {
                            "headphone-off"
                        } else {
                            "headphones"
                        };
                        div()
                            .h(px(56.0)).flex_shrink_0()
                            .px(px(6.0))
                            .border_t_1()
                            .border_color(t.border)
                            .bg(t.surface_0)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .px(px(3.0))
                                    .py(px(3.0))
                                    
                                    .hover(|s| s.bg(t.surface_2))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.open_profile_popover(
                                                self_user_for_pop.clone(),
                                                pop_sid.clone(),
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .size(px(30.0))
                                            .flex_shrink_0()
                                            .child(self.render_avatar_img(
                                                self.user.user.avatar_url.as_deref(),
                                                &self.user.user.display_name,
                                                30.0,
                                                t,
                                            ))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom(px(-1.0))
                                                    .right(px(-1.0))
                                                    .size(px(10.0))
                                                    .bg(t.status_color(&self.user.user.status))
                                                    .border_2()
                                                    .border_color(t.surface_0),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(t.ink)
                                                            .min_w_0().truncate()
                                                            .child(self.user.user.display_name.clone()),
                                                    )
                                                    .when_some(
                                                        self.user.user.community_tag.clone(),
                                                        |el, tag| {
                                                            el.child(
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .child(self.render_community_tag_pill(
                                                                        tag, t, cx,
                                                                    )),
                                                            )
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(Self::truncate_preview(
                                                        &self.user.user.username,
                                                        12,
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .size(px(26.0))
                                            
                                            .hover(|s| s.bg(t.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.mic_muted = !this.mic_muted;
                                                    this.sync_call_voice_state(cx);
                                                }),
                                            )
                                            .child(assets::icon(
                                                mic_icon,
                                                14.0,
                                                if self.mic_muted {
                                                    t.danger.into()
                                                } else {
                                                    t.ink_secondary.into()
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .size(px(26.0))
                                            .hover(|s| s.bg(t.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.deafened = !this.deafened;
                                                    this.sync_call_voice_state(cx);
                                                }),
                                            )
                                            .child(assets::icon(
                                                hp_icon,
                                                14.0,
                                                if self.deafened {
                                                    t.danger.into()
                                                } else {
                                                    t.ink_secondary.into()
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .size(px(26.0))
                                            .hover(|s| s.bg(t.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|_, _, _, cx| {
                                                    cx.emit(WorkspaceEvent::OpenSettings);
                                                }),
                                            )
                                            .child(assets::icon(
                                                "settings",
                                                14.0,
                                                t.ink_secondary.into(),
                                            )),
                                    ),
                            )
                    }),
            )
            .child(self.render_main_pane(cx))
            .when_some(
                active_server_id.clone().filter(|_| self.show_members),
                |el, sid| el.child(self.render_member_list(&sid, cx)),
            )
            .when_some(
                active_group_dm.filter(|_| self.show_members),
                |el, conv| el.child(self.render_group_member_list(&conv, cx)),
            )
            .when_some(
                active_server_id.filter(|_| self.server_dropdown_open),
                |el, sid| el.child(self.render_server_dropdown(sid, cx)),
            )
            .when_some(self.profile_popover.clone(), |el, pop| {
                el.child(self.render_profile_popover(pop, cx))
            })
            .when_some(self.active_modal.clone(), |el, modal| {
                el.child(self.render_modal(modal, cx))
            })
            .when_some(self.incoming_call.clone(), |el, call| {
                el.child(self.render_incoming_call_modal(call, cx))
            })
            .when_some(self.context_menu.clone(), |el, menu| {
                el.child(self.render_context_menu(menu, cx))
            })
    }
}

impl WorkspaceView {
    fn render_community_tag_pill(
        &self,
        tag: CommunityTag,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let icon_name = assets::community_tag_icon_name(&tag.icon);
        let tag_color: Rgba = tag.color.map(rgb).unwrap_or_else(|| t.ink_secondary.into());
        let text = tag.tag.clone();
        let click_tag = tag;
        div()
            .px(px(5.0))
            .py(px(1.0))
            
            .bg(t.surface_3)
            .border_1()
            .border_color(t.border_strong)
            .flex()
            .items_center()
            .gap(px(3.0))
            .text_xs()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(t.ink_secondary)
            .cursor_pointer()
            .hover(|s| s.bg(t.surface_4).text_color(t.ink))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_community_tag_modal(click_tag.clone(), cx);
                }),
            )
            .child(assets::icon(icon_name, 11.0, tag_color))
            .child(text)
    }

    fn render_role_icon_badge(icon_id: &str, color: Option<u32>, t: Theme) -> impl IntoElement {
        let icon_color: Rgba = color.map(rgb).unwrap_or_else(|| t.ink_secondary.into());
        div()
            .flex()
            .items_center()
            .justify_center()
            .child(assets::icon(assets::role_icon_name(icon_id), 13.0, icon_color))
    }

    fn unread_badge(entry: &UnreadEntry, t: Theme) -> impl IntoElement {
        let count = if entry.mention_count > 0 {
            entry.mention_count
        } else {
            entry.unread_count
        };
        let is_mention = entry.mention_count > 0;
        if count > 0 {
            div()
                .px(px(6.0))
                .py(px(1.0))
                
                .bg(if is_mention { t.danger } else { t.primary })
                .text_color(t.ink_on_primary)
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .child(if count > 99 {
                    "99+".to_string()
                } else {
                    count.to_string()
                })
                .into_any_element()
        } else {
            div()
                .size(px(8.0))
                .bg(t.primary)
                .into_any_element()
        }
    }

    fn render_main_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let (title, topic) = self.current_channel_header();
        let active_server_channel = match (&self.nav, &self.pane) {
            (NavSection::Server(sid), MainPane::Channel { id, is_dm: false }) => {
                Some((sid.clone(), id.clone(), title.clone()))
            }
            _ => None,
        };
        let dm_channel_id = match &self.pane {
            MainPane::Channel { id, is_dm: true } => Some(id.clone()),
            _ => None,
        };
        let dm_peer = dm_channel_id
            .as_deref()
            .and_then(|cid| self.dm_peer_for_channel(cid));
        let header_icon = match &self.pane {
            MainPane::Friends => "users",
            MainPane::Channel { id, is_dm: true } if self.conversations.iter().any(|c| &c.id == id && c.kind == "group_dm") => "users",
            MainPane::Channel { is_dm: true, .. } => "at-sign",
            MainPane::Channel { id, is_dm: false } => {
                let is_voice = match &self.nav {
                    NavSection::Server(sid) => self
                        .server_details
                        .get(sid)
                        .and_then(|d| d.channels.iter().find(|c| &c.id == id))
                        .is_some_and(|c| c.kind == "voice"),
                    NavSection::Home => false,
                };
                if is_voice {
                    "volume-2"
                } else {
                    "hash"
                }
            }
        };
        let is_group_dm = dm_channel_id.as_deref().is_some_and(|cid| {
            self.conversations
                .iter()
                .any(|c| c.id == cid && c.kind == "group_dm")
        });
        let is_server = matches!(self.nav, NavSection::Server(_));
        let e2ee_ready = matches!(self.e2ee_status, E2eeStatus::Ready { .. });
        let e2ee_needs_link = matches!(self.e2ee_status, E2eeStatus::NeedsDeviceLink { .. });

        div()
            .flex_1()
            .h_full()
            .bg(t.surface_2)
            .flex()
            .flex_col()
            // channel header
            .child(
                div()
                    .h(px(48.0))
                    .px(px(16.0))
                    .border_b_1()
                    .border_color(t.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(assets::icon(header_icon, 16.0, t.ink_muted.into()))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child(title),
                            )
                            .when(dm_channel_id.is_some() && e2ee_ready, |el| {
                                let peer_click = dm_peer.clone();
                                el.child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(3.0))
                                        
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border)
                                        .hover(|s| s.border_color(t.border_strong).bg(t.surface_4))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some((pid, pname)) = peer_click.clone() {
                                                    this.open_safety_number_modal(pid, pname, cx);
                                                }
                                            }),
                                        )
                                        .child(assets::icon(
                                            "shield-check",
                                            13.0,
                                            t.success.into(),
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_secondary)
                                                .child("Encrypted"),
                                        ),
                                )
                            })
                            .when(dm_channel_id.is_some() && e2ee_needs_link, |el| {
                                el.child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(3.0))
                                        
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.open_link_device_modal(cx);
                                            }),
                                        )
                                        .child(assets::icon(
                                            "shield-alert",
                                            13.0,
                                            t.warning.into(),
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.warning)
                                                .child("Link Device"),
                                        ),
                                )
                            })
                            .when_some(topic.filter(|s| !s.trim().is_empty()), |el, tp| {
                                el.child(div().w(px(1.0)).h(px(14.0)).bg(t.border_strong))
                                    .child(div().text_xs().text_color(t.ink_muted).child(tp))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .when_some(dm_channel_id.clone(), |row, cid| {
                                let cid_voice = cid.clone();
                                let cid_video = cid.clone();
                                let cid_det = cid;
                                row.child(
                                    div()
                                        .size(px(30.0))
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.start_dm_call(cid_voice.clone(), false, cx);
                                            }),
                                        )
                                        .child(assets::icon(
                                            "phone",
                                            15.0,
                                            t.ink_secondary.into(),
                                        )),
                                )
                                .child(
                                    div()
                                        .size(px(30.0))
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.start_dm_call(cid_video.clone(), true, cx);
                                            }),
                                        )
                                        .child(assets::icon(
                                            "video",
                                            15.0,
                                            t.ink_secondary.into(),
                                        )),
                                )
                                .when(is_group_dm, |r| {
                                    r.child(
                                        div()
                                            .size(px(30.0))
                                            .bg(if self.show_members {
                                                t.surface_3
                                            } else {
                                                t.surface_2
                                            })
                                            .hover(|s| s.bg(t.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.show_members = !this.show_members;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(assets::icon(
                                                "users",
                                                15.0,
                                                if self.show_members {
                                                    t.ink.into()
                                                } else {
                                                    t.ink_secondary.into()
                                                },
                                            )),
                                    )
                                })
                                .child(
                                    div()
                                        .px(px(9.))
                                        .py(px(5.))
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.modal_error = None;
                                                this.active_modal =
                                                    Some(WorkspaceModal::ConversationDetails(
                                                        cid_det.clone(),
                                                    ));
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon("info", 14., t.ink_secondary.into()))
                                        .child("Details"),
                                )
                            })
                            .when(self.active_channel_id().is_some(), |row| {
                                row.child(
                                    div()
                                        .size(px(30.0))
                                        
                                        .bg(if self.pins_open {
                                            t.surface_3
                                        } else {
                                            t.surface_2
                                        })
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| this.toggle_pins(cx)),
                                        )
                                        .child(assets::icon(
                                            "pin",
                                            15.0,
                                            if self.pins_open {
                                                t.ink.into()
                                            } else {
                                                t.ink_secondary.into()
                                            },
                                        )),
                                )
                            })
                            .when(is_server, |row| {
                                let perm_target = active_server_channel.clone();
                                row.child(
                                    div()
                                        .size(px(30.0))
                                        
                                        .bg(if self.search_open {
                                            t.surface_3
                                        } else {
                                            t.surface_2
                                        })
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| this.toggle_search(cx)),
                                        )
                                        .child(assets::icon(
                                            "search",
                                            15.0,
                                            if self.search_open {
                                                t.ink.into()
                                            } else {
                                                t.ink_secondary.into()
                                            },
                                        )),
                                )
                                .when_some(perm_target, |r, (sid, cid, ch_title)| {
                                    r.child(
                                        div()
                                            .size(px(30.0))
                                            
                                            .hover(|s| s.bg(t.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.open_channel_permissions_modal(
                                                        sid.clone(),
                                                        cid.clone(),
                                                        ch_title.clone(),
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(assets::icon(
                                                "shield",
                                                15.0,
                                                t.ink_secondary.into(),
                                            )),
                                    )
                                })
                                .child(
                                    div()
                                        .size(px(30.0))
                                        
                                        .bg(if self.show_members {
                                            t.surface_3
                                        } else {
                                            t.surface_2
                                        })
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.show_members = !this.show_members;
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon(
                                            "users",
                                            15.0,
                                            if self.show_members {
                                                t.ink.into()
                                            } else {
                                                t.ink_secondary.into()
                                            },
                                        )),
                                )
                            }),
                    ),
            )
            .when_some(self.render_call_stage(cx), |el, stage| el.child(stage))
            .when(self.pins_open && self.active_channel_id().is_some(), |el| {
                el.child(self.render_pins_panel(cx))
            })
            .when(self.search_open && is_server, |el| {
                el.child(self.render_search_panel(cx))
            })
            .when_some(self.status_banner.clone(), |el, banner| {
                el.child(
                    div()
                        .px(px(16.0))
                        .py(px(8.0))
                        .bg(t.primary_soft)
                        .border_b_1()
                        .border_color(t.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().text_color(t.ink).child(banner))
                        .child(
                            div()
                                .p(px(2.0))
                                
                                .hover(|s| s.bg(t.surface_3))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.status_banner = None;
                                        cx.notify();
                                    }),
                                )
                                .child(assets::icon("x", 13.0, t.ink_muted.into())),
                        ),
                )
            })
            .child(match self.pane.clone() {
                MainPane::Friends => self.render_friends_pane(cx).into_any_element(),
                MainPane::Channel { id, is_dm } => {
                    self.render_chat_pane(id, is_dm, cx).into_any_element()
                }
            })
    }

    fn render_search_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        div()
            .p(px(12.0))
            .bg(t.surface_1)
            .border_b_1()
            .border_color(t.border_strong)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().flex_1().child(self.search_input.clone()))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            
                            .bg(t.surface_3)
                            .text_xs()
                            .text_color(t.ink_secondary)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.search_channel_only = !this.search_channel_only;
                                    cx.notify();
                                }),
                            )
                            .child(if self.search_channel_only {
                                "This Channel"
                            } else {
                                "Entire Server"
                            }),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(7.0))
                            
                            .bg(t.primary)
                            .text_color(t.ink_on_primary)
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.run_search(cx)),
                            )
                            .child(if self.search_loading {
                                "Searching..."
                            } else {
                                "Search"
                            }),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(6.0))
                            
                            .bg(t.surface_3)
                            .text_xs()
                            .text_color(t.ink_muted)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.search_open = false;
                                    cx.notify();
                                }),
                            )
                            .child("×"),
                    ),
            )
            .when_some(self.search_error.clone(), |el, err| {
                el.child(div().text_xs().text_color(t.danger).child(err))
            })
            .when(self.search_executed && !self.search_loading, |el| {
                if self.search_results.is_empty() {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(t.ink_muted)
                            .child("No matching messages found."),
                    )
                } else {
                    el.child(
                        div()
                            .id("search-results-scroll")
                            .max_h(px(210.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(self.search_results.iter().map(|m| {
                                let ts = m
                                    .created_at
                                    .get(0..16)
                                    .unwrap_or(&m.created_at)
                                    .replace('T', " ");
                                div()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    
                                    .bg(t.surface_2)
                                    .border_1()
                                    .border_color(t.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink)
                                                    .child(m.author.display_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(ts),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_secondary)
                                            .child(m.content.clone()),
                                    )
                            })),
                    )
                }
            })
    }

    fn render_friends_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let active_tab = self.friends_tab;
        let online_friends: Vec<Friend> = self
            .friends
            .iter()
            .filter(|f| f.user.status != "offline")
            .cloned()
            .collect();
        let pending_count =
            self.friend_requests.incoming.len() + self.friend_requests.outgoing.len();
        let tab_btn = |tab: FriendsTab, label: String, badge: Option<usize>| {
            let is_active = active_tab == tab;
            div()
                .px(px(12.0))
                .py(px(6.0))
                .bg(if is_active {
                    t.surface_3
                } else {
                    t.surface_1
                })
                .border_1()
                .border_color(if is_active { t.primary } else { t.border })
                .hover(|s| s.bg(t.surface_3))
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_xs()
                .font_weight(if is_active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(if is_active { t.ink } else { t.ink_secondary })
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.friends_tab = tab;
                        cx.notify();
                    }),
                )
                .child(label)
                .when_some(badge.filter(|&n| n > 0), |el, n| {
                    el.child(
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            .bg(t.danger)
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink_on_primary)
                            .child(n.to_string()),
                    )
                })
        };

        let visible_friends: Vec<Friend> = match active_tab {
            FriendsTab::Online => online_friends.clone(),
            _ => self.friends.clone(),
        };

        div()
            .id("friends-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            // tabs bar
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .pb(px(10.0))
                    .border_b_1()
                    .border_color(t.border)
                    .child(tab_btn(
                        FriendsTab::All,
                        format!("All ({})", self.friends.len()),
                        None,
                    ))
                    .child(tab_btn(
                        FriendsTab::Online,
                        format!("Online ({})", online_friends.len()),
                        None,
                    ))
                    .child(tab_btn(
                        FriendsTab::Pending,
                        format!("Pending ({pending_count})"),
                        Some(self.friend_requests.incoming.len()),
                    ))
                    .child(tab_btn(FriendsTab::Add, "Add Friend".into(), None)),
            )
            // add friend tab
            .when(active_tab == FriendsTab::Add, |el| {
                el.child(
                    div()
                        .p(px(16.0))
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border)
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .max_w(px(560.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.ink)
                                .child("ADD FRIEND"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Enter an OrangChat username to send a friend request."),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(div().flex_1().child(self.add_friend_input.clone()))
                                .child(
                                    div()
                                        .px(px(14.0))
                                        .py(px(8.0))
                                        .bg(t.primary)
                                        .text_color(t.ink_on_primary)
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.send_friend_request(cx);
                                            }),
                                        )
                                        .child(assets::icon(
                                            "user-plus",
                                            14.0,
                                            t.ink_on_primary.into(),
                                        ))
                                        .child("Send Request"),
                                ),
                        ),
                )
            })
            .when(active_tab == FriendsTab::Pending, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.ink_muted)
                                        .child(format!(
                                            "INCOMING REQUESTS — {}",
                                            self.friend_requests.incoming.len()
                                        )),
                                )
                                .when(self.friend_requests.incoming.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child("No incoming friend requests."),
                                    )
                                })
                                .children(self.friend_requests.incoming.iter().map(|req| {
                                    let rid_acc = req.id.clone();
                                    let rid_dec = req.id.clone();
                                    let u_pop = req.user.clone();
                                    div()
                                        .px(px(12.0))
                                        .py(px(8.0))
                                        .bg(t.surface_1)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(10.0))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_profile_popover(
                                                            u_pop.clone(),
                                                            None,
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(self.render_avatar_img(
                                                    req.user.avatar_url.as_deref(),
                                                    &req.user.display_name,
                                                    32.0,
                                                    t,
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(
                                                                    gpui::FontWeight::MEDIUM,
                                                                )
                                                                .text_color(t.ink)
                                                                .child(
                                                                    req.user.display_name.clone(),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(format!(
                                                                    "@{} · Incoming Friend Request",
                                                                    req.user.username
                                                                )),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .bg(t.success)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.accept_friend_request(
                                                                    rid_acc.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "check",
                                                            12.0,
                                                            t.ink_on_primary.into(),
                                                        ))
                                                        .child("Accept"),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.border)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .text_xs()
                                                        .text_color(t.danger)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.remove_friend_request(
                                                                    rid_dec.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "x",
                                                            12.0,
                                                            t.danger.into(),
                                                        ))
                                                        .child("Decline"),
                                                ),
                                        )
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.ink_muted)
                                        .child(format!(
                                            "OUTGOING REQUESTS — {}",
                                            self.friend_requests.outgoing.len()
                                        )),
                                )
                                .when(self.friend_requests.outgoing.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child("No pending outgoing requests."),
                                    )
                                })
                                .children(self.friend_requests.outgoing.iter().map(|req| {
                                    let rid_cancel = req.id.clone();
                                    let u_pop = req.user.clone();
                                    div()
                                        .px(px(12.0))
                                        .py(px(8.0))
                                        .bg(t.surface_1)
                                        .border_1()
                                        .border_color(t.border)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(10.0))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_profile_popover(
                                                            u_pop.clone(),
                                                            None,
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(self.render_avatar_img(
                                                    req.user.avatar_url.as_deref(),
                                                    &req.user.display_name,
                                                    32.0,
                                                    t,
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(
                                                                    gpui::FontWeight::MEDIUM,
                                                                )
                                                                .text_color(t.ink)
                                                                .child(
                                                                    req.user.display_name.clone(),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(format!(
                                                                    "@{} · Outgoing Friend Request",
                                                                    req.user.username
                                                                )),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(5.0))
                                                .bg(t.surface_3)
                                                .border_1()
                                                .border_color(t.border)
                                                .hover(|s| s.bg(t.surface_4))
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .text_xs()
                                                .text_color(t.danger)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.remove_friend_request(
                                                            rid_cancel.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(assets::icon("x", 12.0, t.danger.into()))
                                                .child("Cancel"),
                                        )
                                })),
                        ),
                )
            })
            .when(
                matches!(active_tab, FriendsTab::All | FriendsTab::Online),
                |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink_muted)
                                    .child(if active_tab == FriendsTab::Online {
                                        format!("ONLINE FRIENDS — {}", visible_friends.len())
                                    } else {
                                        format!("ALL FRIENDS — {}", visible_friends.len())
                                    }),
                            )
                            .when(visible_friends.is_empty(), |col| {
                                col.child(div().text_sm().text_color(t.ink_muted).child(
                                    if active_tab == FriendsTab::Online {
                                        "No friends are currently online."
                                    } else {
                                        "No friends yet. Open the Add Friend tab to add someone!"
                                    },
                                ))
                            })
                            .children(visible_friends.into_iter().map(|f| {
                                let uid = f.user.id.clone();
                                let uid_rm = f.user.id.clone();
                                let u_pop = f.user.clone();
                                let u_ctx = f.user.clone();
                                div()
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .bg(t.surface_1)
                                    .border_1()
                                    .border_color(t.border)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(
                                            move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                                this.open_context_menu(
                                                    ev.position,
                                                    menus::ContextMenuTarget::User {
                                                        user: u_ctx.clone(),
                                                        server_id: None,
                                                    },
                                                    cx,
                                                );
                                            },
                                        ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.open_profile_popover(
                                                        u_pop.clone(),
                                                        None,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .size(px(34.0))
                                                    .flex_shrink_0()
                                                    .child(self.render_avatar_img(
                                                        f.user.avatar_url.as_deref(),
                                                        &f.user.display_name,
                                                        34.0,
                                                        t,
                                                    ))
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .bottom(px(-1.0))
                                                            .right(px(-1.0))
                                                            .size(px(10.0))
                                                            .bg(t.status_color(&f.user.status))
                                                            .border_2()
                                                            .border_color(t.surface_1),
                                                    ),
                                            )
                                            .child(
                                                div().text_sm().child(f.user.display_name.clone()),
                                            )
                                            .when_some(f.user.community_tag.clone(), |row, tag| {
                                                row.child(
                                                    self.render_community_tag_pill(tag, t, cx),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(format!("@{}", f.user.username)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .px(px(10.0))
                                                    .py(px(4.0))
                                                    .bg(t.surface_3)
                                                    .border_1()
                                                    .border_color(t.border)
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .text_xs()
                                                    .text_color(t.ink)
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.open_dm_with_user(
                                                                uid.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                                    .child(assets::icon(
                                                        "message-square",
                                                        12.0,
                                                        t.ink.into(),
                                                    ))
                                                    .child("Message"),
                                            )
                                            .child(
                                                div()
                                                    .px(px(10.0))
                                                    .py(px(4.0))
                                                    .bg(t.surface_3)
                                                    .border_1()
                                                    .border_color(t.border)
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .text_xs()
                                                    .text_color(t.danger)
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.remove_friend(uid_rm.clone(), cx);
                                                        }),
                                                    )
                                                    .child(assets::icon(
                                                        "user-minus",
                                                        12.0,
                                                        t.danger.into(),
                                                    ))
                                                    .child("Remove"),
                                            ),
                                    )
                            })),
                    )
                },
            )
    }

    fn render_inline_markdown(&self, line: &str, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let mut nodes: Vec<gpui::AnyElement> = Vec::new();
        let mut rest = line;
        while !rest.is_empty() {
            if let Some(after_tick) = rest.strip_prefix('`') {
                if let Some(end) = after_tick.find('`') {
                    let code = after_tick[..end].to_string();
                    nodes.push(
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            
                            .bg(t.surface_0)
                            .border_1()
                            .border_color(t.border)
                            .font_family("Adwaita Mono")
                            .text_xs()
                            .text_color(t.ink)
                            .child(code)
                            .into_any_element(),
                    );
                    rest = &after_tick[end + 1..];
                    continue;
                }
            }
            if let Some(after_bold) = rest.strip_prefix("**") {
                if let Some(end) = after_bold.find("**") {
                    let bold_txt = after_bold[..end].to_string();
                    nodes.push(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink)
                            .child(bold_txt)
                            .into_any_element(),
                    );
                    rest = &after_bold[end + 2..];
                    continue;
                }
            }
            let next_tick = rest.find('`');
            let next_bold = rest.find("**");
            let next_http = rest.find("http://").into_iter().chain(rest.find("https://")).min();
            let stop = [next_tick, next_bold, next_http]
                .into_iter()
                .flatten()
                .min();
            match stop {
                Some(0) => {
                    if rest.starts_with("http://") || rest.starts_with("https://") {
                        let end = rest
                            .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\''))
                            .unwrap_or(rest.len());
                        let url_str = rest[..end].to_string();
                        let open_url = url_str.clone();
                        nodes.push(
                            div()
                                .text_sm()
                                .text_color(t.info)
                                .underline()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        if let Err(e) = platform::open_external_url(&open_url) {
                                            this.status_banner = Some(e);
                                            cx.notify();
                                        }
                                    }),
                                )
                                .child(url_str)
                                .into_any_element(),
                        );
                        rest = &rest[end..];
                    } else {
                        let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                        let s = rest[..ch_len].to_string();
                        nodes.push(div().text_sm().text_color(t.ink_secondary).child(s).into_any_element());
                        rest = &rest[ch_len..];
                    }
                }
                Some(idx) => {
                    let chunk = rest[..idx].to_string();
                    nodes.push(
                        div()
                            .text_sm()
                            .text_color(t.ink_secondary)
                            .child(chunk)
                            .into_any_element(),
                    );
                    rest = &rest[idx..];
                }
                None => {
                    let chunk = rest.to_string();
                    nodes.push(
                        div()
                            .text_sm()
                            .text_color(t.ink_secondary)
                            .child(chunk)
                            .into_any_element(),
                    );
                    break;
                }
            }
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.0))
            .children(nodes)
    }

    fn render_message_markdown(&self, text: &str, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let mut blocks: Vec<gpui::AnyElement> = Vec::new();
        let mut in_fence = false;
        let mut fence_lines: Vec<String> = Vec::new();
        for line in text.lines() {
            if line.trim_start().starts_with("```") {
                if in_fence {
                    let code_body = fence_lines.join("\n");
                    fence_lines.clear();
                    in_fence = false;
                    blocks.push(
                        div()
                            .my(px(2.0))
                            .px(px(10.0))
                            .py(px(8.0))
                            
                            .bg(t.surface_0)
                            .border_1()
                            .border_color(t.border)
                            .font_family("Adwaita Mono")
                            .text_xs()
                            .text_color(t.ink)
                            .child(code_body)
                            .into_any_element(),
                    );
                } else {
                    in_fence = true;
                }
                continue;
            }
            if in_fence {
                fence_lines.push(line.to_string());
                continue;
            }
            if let Some(quoted) = line.strip_prefix("> ") {
                blocks.push(
                    div()
                        .pl(px(10.0))
                        .py(px(2.0))
                        .border_l_2()
                        .border_color(t.border_strong)
                        .child(self.render_inline_markdown(quoted, t, cx))
                        .into_any_element(),
                );
            } else if line.contains('`')
                || line.contains("**")
                || line.contains("http://")
                || line.contains("https://")
            {
                blocks.push(
                    self.render_inline_markdown(line, t, cx)
                        .into_any_element(),
                );
            } else {
                blocks.push(
                    div()
                        .text_sm()
                        .text_color(t.ink_secondary)
                        .child(line.to_string())
                        .into_any_element(),
                );
            }
        }
        if in_fence && !fence_lines.is_empty() {
            blocks.push(
                div()
                    .my(px(2.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    
                    .bg(t.surface_0)
                    .border_1()
                    .border_color(t.border)
                    .font_family("Adwaita Mono")
                    .text_xs()
                    .text_color(t.ink)
                    .child(fence_lines.join("\n"))
                    .into_any_element(),
            );
        }
        div().flex().flex_col().gap(px(2.0)).children(blocks)
    }

    fn render_chat_pane(
        &mut self,
        channel_id: String,
        is_dm: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let msgs: Vec<Message> = self
            .messages_by_channel
            .get(&channel_id)
            .cloned()
            .unwrap_or_default();
        for m in &msgs {
            for att in &m.attachments {
                if is_image_attachment(&att.content_type, &att.filename) {
                    if let Some(th) = att.thumbhash.as_deref() {
                        let _ = self.get_or_decode_thumbhash(th);
                    }
                }
            }
        }
        let has_older = self
            .next_cursor_by_channel
            .get(&channel_id)
            .is_some_and(|c| c.is_some());
        let typing_label = self.active_typing_label(&channel_id);
        let self_user_id = self.user.user.id.clone();
        let reply_lookup: HashMap<String, (String, String)> = msgs
            .iter()
            .map(|m| {
                let snippet = match self.resolved_message_text(m) {
                    Some(txt) if !txt.is_empty() => Self::truncate_preview(&txt, 60),
                    _ if m.is_encrypted() => "Encrypted message".to_string(),
                    _ => Self::truncate_preview(&m.content, 60),
                };
                (m.id.clone(), (m.author.display_name.clone(), snippet))
            })
            .collect();
        let older_channel_id = channel_id.clone();
        let quick_react_target = self.quick_react_message_id.clone();
        let is_editing = self.editing_message.is_some();
        let active_server_id = match &self.nav {
            NavSection::Server(sid) => Some(sid.clone()),
            NavSection::Home => None,
        };
        let needs_device_link = matches!(self.e2ee_status, E2eeStatus::NeedsDeviceLink { .. });
        let is_encrypted_channel = is_dm
            || self.channel_e2ee_cache.get(&channel_id).copied().unwrap_or(false)
            || msgs.iter().any(|m| m.is_encrypted());

        let background = self.conversations.iter().find(|c| c.id == channel_id)
            .and_then(|c| self.cached_image(c.background_url.as_deref()));
        let has_background = background.is_some();
        let mut prev_author: Option<String> = None;
        let mut prev_time: Option<chrono::DateTime<chrono::FixedOffset>> = None;
        let msg_rows: Vec<(Message, bool)> = msgs
            .into_iter()
            .map(|m| {
                let parsed_t = chrono::DateTime::parse_from_rfc3339(&m.created_at).ok();
                let compact = m.reply_to_id.is_none()
                    && prev_author.as_deref() == Some(m.author.id.as_str())
                    && match (prev_time, parsed_t) {
                        (Some(a), Some(b)) => (b - a).num_seconds().abs() < 300,
                        _ => false,
                    };
                prev_author = Some(m.author.id.clone());
                prev_time = parsed_t;
                (m, compact)
            })
            .collect();

        div().relative().overflow_hidden()
            .when_some(background, |el,bg| el.child(div().absolute().inset_0().opacity(0.36)
                .child(img(bg).size_full().object_fit(gpui::ObjectFit::Cover))))
            .flex_1()
            .flex()
            .flex_col()
            .min_h(px(0.0))
            .when(is_encrypted_channel && needs_device_link, |el| {
                el.child(
                    div()
                        .mx(px(16.0))
                        .mt(px(10.0))
                        .px(px(12.0))
                        .py(px(9.0))
                        
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border_strong)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(assets::icon("shield-alert", 16.0, t.warning.into()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink)
                                        .child("Link this device to read and send encrypted messages"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(5.0))
                                
                                .bg(t.primary)
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.ink_on_primary)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.open_link_device_modal(cx);
                                    }),
                                )
                                .child("Link with Code"),
                        ),
                )
            })
            .child(
                div()
                    .id("message-list-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .track_scroll(&self.message_scroll)
                    .px(px(14.0))
                    .py(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .when(has_older, |el| {
                        let cid = older_channel_id.clone();
                        el.child(
                            div()
                                .flex()
                                .justify_center()
                                .pb(px(8.0))
                                .child(
                                    div()
                                        .px(px(14.0))
                                        .py(px(5.0))
                                        
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.load_older_messages(cid.clone(), cx);
                                            }),
                                        )
                                        .child(if self.loading_older {
                                            "Loading older messages..."
                                        } else {
                                            "Load older messages"
                                        }),
                                ),
                        )
                    })
                    .when(self.loading_messages && msg_rows.is_empty(), |el| {
                        el.child(
                            div()
                                .text_sm()
                                .text_color(t.ink_muted)
                                .child("Loading messages..."),
                        )
                    })
                    .when(!self.loading_messages && msg_rows.is_empty(), |el| {
                        el.child(
                            div()
                                .text_sm()
                                .text_color(t.ink_muted)
                                .child("No messages in this channel yet."),
                        )
                    })
                    .children(msg_rows.into_iter().map(|(msg, is_compact)| {
                        let is_enc = msg.is_encrypted();
                        let is_own = msg.author.id == self_user_id;
                        let decrypted_text = if is_enc {
                            self.resolved_message_text(&msg)
                        } else {
                            None
                        };
                        let decrypt_err = self.decrypt_errors_by_id.get(&msg.id).cloned();
                        let effective_text: Option<String> = if is_enc {
                            decrypted_text.clone()
                        } else if !msg.content.is_empty() {
                            Some(msg.content.clone())
                        } else {
                            None
                        };
                        let fallback_notice = if is_enc && decrypted_text.is_none() {
                            if needs_device_link {
                                Some("Encrypted — link this device to decrypt".to_string())
                            } else if let Some(err) = decrypt_err {
                                Some(format!("Encrypted — {err}"))
                            } else {
                                Some("Decrypting...".to_string())
                            }
                        } else if effective_text.is_none() {
                            if let Some(notice) = &msg.system_notice {
                                Some(format!("[{notice}]"))
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        let ts = msg
                            .created_at
                            .get(11..16)
                            .unwrap_or(&msg.created_at)
                            .to_string();
                        let is_edited = msg.edited_at.is_some();

                        let reply_preview = msg.reply_to_id.as_ref().map(|rid| {
                            if let Some((author, snippet)) = reply_lookup.get(rid) {
                                format!("{author}: {snippet}")
                            } else {
                                "Replying to an earlier message".to_string()
                            }
                        });

                        let show_quick_react = quick_react_target.as_deref() == Some(&msg.id);
                        let msg_for_reply = msg.clone();
                        let msg_for_edit = msg.clone();
                        let msg_for_task = msg.clone();
                        let msg_for_rtask = msg.clone();
                        let author_for_pop = msg.author.clone();
                        let author_for_pop_av = msg.author.clone();
                        let author_for_ctx = msg.author.clone();
                        let author_for_ctx_av = msg.author.clone();
                        let pop_server_id = active_server_id.clone();
                        let pop_server_id_av = active_server_id.clone();
                        let ctx_server_id = active_server_id.clone();
                        let ctx_server_id_av = active_server_id.clone();
                        let can_manage_msg = active_server_id
                            .as_deref()
                            .is_some_and(|sid| self.has_server_permission(sid, 8));
                        let del_ch = msg.channel_id.clone();
                        let del_id = msg.id.clone();
                        let pin_ch = msg.channel_id.clone();
                        let pin_id = msg.id.clone();
                        let is_pinned = msg.pinned;
                        let qr_toggle_id = msg.id.clone();
                        let react_ch = msg.channel_id.clone();
                        let react_mid = msg.id.clone();
                        let attachments = msg.attachments.clone();
                        let chess_snippet = if self.config.orangmate_embeds {
                            effective_text.as_deref().and_then(detect_chess_game)
                        } else {
                            None
                        };

                        let author_role_icon = active_server_id
                            .as_deref()
                            .and_then(|sid| self.member_role_icon(sid, &msg.author.id));
                        let author_name_color = active_server_id
                            .as_deref()
                            .and_then(|sid| self.member_display_color(sid, &msg.author))
                            .or(msg.author.name_color)
                            .map(rgb)
                            .map(Into::into)
                            .unwrap_or(t.ink);
                        let author_community_tag = msg.author.community_tag.clone();
                        let can_task = effective_text.is_some() || !attachments.is_empty();

                        let action_bar = div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .px(px(4.0))
                            .py(px(2.0))
                            
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border)
                            .when(!is_dm, |actions| {
                                actions
                                    .child(
                                        div()
                                            .size(px(24.0))
                                            
                                            .hover(|s| s.bg(t.surface_3))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    if this.quick_react_message_id.as_deref()
                                                        == Some(qr_toggle_id.as_str())
                                                    {
                                                        this.quick_react_message_id = None;
                                                    } else {
                                                        this.quick_react_message_id =
                                                            Some(qr_toggle_id.clone());
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child(assets::icon("smile", 13.0, t.ink_muted.into())),
                                    )
                            })
                            .child(
                                div()
                                    .size(px(24.0))
                                    
                                    .hover(|s| s.bg(t.surface_3))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.start_reply(msg_for_reply.clone(), cx);
                                        }),
                                    )
                                    .child(assets::icon("reply", 13.0, t.ink_muted.into())),
                            )
                            .when(!is_dm, |actions| {
                                actions.child(
                                    div()
                                        .size(px(24.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.toggle_pin_message(
                                                    pin_ch.clone(),
                                                    pin_id.clone(),
                                                    is_pinned,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(assets::icon(
                                            "pin",
                                            13.0,
                                            if is_pinned {
                                                t.ink.into()
                                            } else {
                                                t.ink_muted.into()
                                            },
                                        )),
                                )
                            })
                            .when(can_task, |actions| {
                                actions.child(
                                    div()
                                        .size(px(24.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.add_message_as_task(&msg_for_task, cx);
                                            }),
                                        )
                                        .child(assets::icon(
                                            "list-todo",
                                            13.0,
                                            t.ink_muted.into(),
                                        )),
                                )
                            })
                            .when(!is_dm && is_own && !is_enc, |actions| {
                                actions.child(
                                    div()
                                        .size(px(24.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.start_edit(msg_for_edit.clone(), cx);
                                            }),
                                        )
                                        .child(assets::icon("pencil", 13.0, t.ink_muted.into())),
                                )
                            })
                            .when(is_own, |actions| {
                                actions.child(
                                    div()
                                        .size(px(24.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.delete_message(
                                                    del_ch.clone(),
                                                    del_id.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(assets::icon("trash-2", 13.0, t.danger.into())),
                                )
                            });

                        let content_col = div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .when(!is_compact, |col| {
                                col.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(author_name_color)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.open_profile_popover(
                                                                    author_for_pop.clone(),
                                                                    pop_server_id.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .on_mouse_down(
                                                            MouseButton::Right,
                                                            cx.listener(
                                                                move |this,
                                                                      ev: &gpui::MouseDownEvent,
                                                                      _,
                                                                      cx| {
                                                                    cx.stop_propagation();
                                                                    this.open_context_menu(
                                                                        ev.position,
                                                                        menus::ContextMenuTarget::User {
                                                                            user: author_for_ctx
                                                                                .clone(),
                                                                            server_id: ctx_server_id
                                                                                .clone(),
                                                                        },
                                                                        cx,
                                                                    );
                                                                },
                                                            ),
                                                        )
                                                        .child(msg.author.display_name.clone()),
                                                )
                                                .when_some(
                                                    author_role_icon,
                                                    |el, (icon_id, col)| {
                                                        el.child(Self::render_role_icon_badge(
                                                            &icon_id, col, t,
                                                        ))
                                                    },
                                                )
                                                .when_some(author_community_tag, |el, tag| {
                                                    el.child(
                                                        self.render_community_tag_pill(tag, t, cx),
                                                    )
                                                })
                                                .when(is_pinned, |el| {
                                                    el.child(
                                                        div()
                                                            .px(px(5.0))
                                                            .py(px(1.0))
                                                            
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border_strong)
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(3.0))
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .child(assets::icon(
                                                                "pin",
                                                                10.0,
                                                                t.ink_muted.into(),
                                                            ))
                                                            .child("PINNED"),
                                                    )
                                                })
                                                .when(is_enc, |el| {
                                                    el.child(assets::icon(
                                                        "lock",
                                                        11.0,
                                                        t.ink_muted.into(),
                                                    ))
                                                })
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family("Adwaita Mono")
                                                        .text_color(t.ink_muted)
                                                        .child(if is_edited {
                                                            format!("{ts} (edited)")
                                                        } else {
                                                            ts.clone()
                                                        }),
                                                ),
                                        )
                                        .child(action_bar.into_any_element()),
                                )
                            })
                            .when(is_compact, |col| {
                                col.child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div().flex_1().child(
                                                if let Some(txt) = effective_text.as_deref() {
                                                    self.render_message_markdown(txt, t, cx)
                                                        .into_any_element()
                                                } else if let Some(notice) = fallback_notice.clone()
                                                {
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .when(is_enc, |el| {
                                                            el.child(assets::icon(
                                                                "lock",
                                                                12.0,
                                                                t.ink_muted.into(),
                                                            ))
                                                        })
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .italic()
                                                                .text_color(t.ink_muted)
                                                                .child(notice),
                                                        )
                                                        .into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                },
                                            ),
                                        ),
                                )
                            })
                            .when(!is_compact, |col| {
                                col.child(if let Some(txt) = effective_text.as_deref() {
                                    self.render_message_markdown(txt, t, cx).into_any_element()
                                } else if let Some(notice) = fallback_notice {
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .when(is_enc, |el| {
                                            el.child(assets::icon("lock", 12.0, t.ink_muted.into()))
                                        })
                                        .child(
                                            div()
                                                .text_sm()
                                                .italic()
                                                .text_color(t.ink_muted)
                                                .child(notice),
                                        )
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                            })
                            .when(!attachments.is_empty(), |el| {
                                let base = self.api.base_url();
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .pt(px(4.0))
                                        .children(attachments.into_iter().map(|att| {
                                            let exp_label = self
                                                .attachment_expires
                                                .get(&att.id)
                                                .cloned()
                                                .or_else(|| {
                                                    if att.url.contains("/orangmove/")
                                                        || att.url.contains("move.oranges.lt")
                                                        || att.size >= ORANGMOVE_THRESHOLD_BYTES
                                                    {
                                                        Some("Expires automatically".into())
                                                    } else {
                                                        None
                                                    }
                                                });
                                            let full_url = if att.url.starts_with("http://")
                                                || att.url.starts_with("https://")
                                            {
                                                att.url.clone()
                                            } else {
                                                format!("{base}{}", att.url)
                                            };
                                            let is_audio = picker::is_audio_attachment(
                                                &att.content_type,
                                                &att.filename,
                                            );
                                            if is_audio {
                                                return self
                                                    .render_audio_attachment_player(
                                                        &att,
                                                        full_url,
                                                        t,
                                                        cx,
                                                    )
                                                    .into_any_element();
                                            }
                                            let is_img = is_image_attachment(
                                                &att.content_type,
                                                &att.filename,
                                            );
                                            let cached_img = if is_img {
                                                self.image_cache
                                                    .get(&full_url)
                                                    .and_then(|o| o.clone())
                                            } else {
                                                None
                                            };
                                            let thumbhash_img = if is_img && cached_img.is_none() {
                                                att.thumbhash
                                                    .as_deref()
                                                    .map(str::trim)
                                                    .and_then(|k| self.thumbhash_cache.get(k))
                                                    .and_then(|o| o.clone())
                                            } else {
                                                None
                                            };
                                            let (ph_w, ph_h) = match (att.width, att.height) {
                                                (Some(w), Some(h)) if w > 0 && h > 0 => {
                                                    let scale = (320.0 / w as f32)
                                                        .min(220.0 / h as f32)
                                                        .min(1.0);
                                                    (
                                                        (w as f32 * scale).clamp(80.0, 320.0),
                                                        (h as f32 * scale).clamp(60.0, 220.0),
                                                    )
                                                }
                                                _ => (240.0, 160.0),
                                            };
                                            let open_img_url = full_url.clone();
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.0))
                                                .when_some(cached_img, |box_el, image| {
                                                    let click_url = open_img_url.clone();
                                                    box_el.child(
                                                        div()
                                                            .max_w(px(360.0))
                                                            .max_h(px(260.0))
                                                            .overflow_hidden()
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Err(e) = platform::open_external_url(&click_url) {
                                                                            this.status_banner = Some(e);
                                                                            cx.notify();
                                                                        }
                                                                    },
                                                                ),
                                                            )
                                                            .child(
                                                                img(image)
                                                                    .max_w(px(360.0))
                                                                    .max_h(px(260.0)),
                                                            ),
                                                    )
                                                })
                                                .when_some(thumbhash_img, |box_el, ph_img| {
                                                    box_el.child(
                                                        div()
                                                            .w(px(ph_w))
                                                            .h(px(ph_h))
                                                            .overflow_hidden()
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .child(
                                                                img(ph_img)
                                                                    .w(px(ph_w))
                                                                    .h(px(ph_h))
                                                                    .object_fit(
                                                                        gpui::ObjectFit::Cover,
                                                                    ),
                                                            ),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(7.0))
                                                        
                                                        .bg(t.surface_1)
                                                        .border_1()
                                                        .border_color(t.border_strong)
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(3.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap(px(8.0))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(6.0))
                                                                        .child(assets::icon(
                                                                            "paperclip",
                                                                            13.0,
                                                                            t.ink_muted.into(),
                                                                        ))
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .font_weight(
                                                                                    gpui::FontWeight::MEDIUM,
                                                                                )
                                                                                .text_color(t.ink)
                                                                                .child(format!(
                                                                                    "{} ({})",
                                                                                    att.filename,
                                                                                    format_bytes(
                                                                                        att.size
                                                                                    )
                                                                                )),
                                                                        ),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px(px(8.0))
                                                                        .py(px(3.0))
                                                                        
                                                                        .bg(t.surface_3)
                                                                        .border_1()
                                                                        .border_color(t.border)
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(4.0))
                                                                        .text_xs()
                                                                        .text_color(t.ink_secondary)
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(
                                                                                move |this, _, _, cx| {
                                                                                    if let Err(e) = platform::open_external_url(&full_url) {
                                                                                        this.status_banner = Some(e);
                                                                                        cx.notify();
                                                                                    }
                                                                                },
                                                                            ),
                                                                        )
                                                                        .child(assets::icon(
                                                                            "external-link",
                                                                            11.0,
                                                                            t.ink_secondary.into(),
                                                                        ))
                                                                        .child("Open"),
                                                                ),
                                                        )
                                                        .when_some(exp_label, |card, exp| {
                                                            card.child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .flex_wrap()
                                                                    .gap(px(8.0))
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(t.ink_muted)
                                                                            .child(exp),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(
                                                                                t.ink_secondary,
                                                                            )
                                                                            .underline()
                                                                            .cursor_pointer()
                                                                            .on_mouse_down(
                                                                                MouseButton::Left,
                                                                                cx.listener(
                                                                                    |this, _, _, cx| {
                                                                                        if let Err(e) = platform::open_external_url(ORANGMOVE_URL) {
                                                                                            this.status_banner = Some(e);
                                                                                            cx.notify();
                                                                                        }
                                                                                    },
                                                                                ),
                                                                            )
                                                                            .child("This was made into reality by OrangMove service!"),
                                                                    ),
                                                            )
                                                        }),
                                                )
                                                .into_any_element()
                                        })),
                                )
                            })
                            .when_some(chess_snippet, |el, snippet| {
                                el.child(
                                    div()
                                        .mt(px(4.0))
                                        .px(px(10.0))
                                        .py(px(8.0))
                                        
                                        .bg(t.surface_1)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .size(px(28.0))
                                                        
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.border)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(assets::icon(
                                                            "chess",
                                                            15.0,
                                                            t.ink.into(),
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(t.ink)
                                                                .child("OrangMate Chess Position"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_family("Adwaita Mono")
                                                                .text_color(t.ink_muted)
                                                                .child(snippet),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(5.0))
                                                
                                                .bg(t.primary)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        if let Err(e) = platform::open_external_url(
                                                            ORANGMATE_URL,
                                                        ) {
                                                            this.status_banner = Some(e);
                                                            cx.notify();
                                                        }
                                                    }),
                                                )
                                                .child("Analyze in OrangMate"),
                                        ),
                                )
                            })
                            .when(show_quick_react, |el| {
                                let qr_ch = react_ch.clone();
                                let qr_mid = react_mid.clone();
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .pt(px(2.0))
                                        .children(QUICK_REACT_EMOJIS.iter().map(|emoji| {
                                            let ch = qr_ch.clone();
                                            let mid = qr_mid.clone();
                                            let em = (*emoji).to_string();
                                            div()
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                
                                                .bg(t.surface_1)
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .text_xs()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.toggle_reaction(
                                                            ch.clone(),
                                                            mid.clone(),
                                                            em.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(*emoji)
                                        })),
                                )
                            })
                            .when(!msg.reactions.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(6.0))
                                        .pt(px(3.0))
                                        .children(msg.reactions.into_iter().map(|r| {
                                            let ch = react_ch.clone();
                                            let mid = react_mid.clone();
                                            let em = r.emoji.clone();
                                            div()
                                                .px(px(8.0))
                                                .py(px(2.0))
                                                
                                                .border_1()
                                                .border_color(if r.me {
                                                    t.primary
                                                } else {
                                                    t.border_strong
                                                })
                                                .bg(if r.me {
                                                    t.primary_soft
                                                } else {
                                                    t.surface_1
                                                })
                                                .text_xs()
                                                .text_color(if r.me {
                                                    t.ink
                                                } else {
                                                    t.ink_secondary
                                                })
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.toggle_reaction(
                                                            ch.clone(),
                                                            mid.clone(),
                                                            em.clone(),
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(format!("{} {}", r.emoji, r.count))
                                        })),
                                )
                            });

                        div()
                            .px(px(8.0))
                            .py(px(if self.config.compact_mode { 1.0 } else if is_compact { 2.0 } else { 6.0 }))
                            .mt(px(if is_compact || self.config.compact_mode { 0.0 } else { 6.0 }))
                            
                            .when(!has_background, |el| el.bg(t.surface_2))
                            .hover(|s| s.bg(t.surface_3))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                    this.open_context_menu(
                                        ev.position,
                                        menus::ContextMenuTarget::Message {
                                            msg: msg_for_rtask.clone(),
                                            is_dm,
                                            is_own,
                                            can_manage: can_manage_msg,
                                        },
                                        cx,
                                    );
                                }),
                            )
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .when_some(reply_preview, |el, quote| {
                                el.child(
                                    div()
                                        .pl(px(50.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(assets::icon("reply", 11.0, t.ink_muted.into()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child(quote),
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(12.0))
                                    .when(!is_compact, |row| {
                                        row.child(
                                            self.render_avatar_img(
                                                msg.author.avatar_url.as_deref(),
                                                &msg.author.display_name,
                                                38.0,
                                                t,
                                            )
                                            .border_1()
                                            .border_color(t.border)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.open_profile_popover(
                                                        author_for_pop_av.clone(),
                                                        pop_server_id_av.clone(),
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .on_mouse_down(
                                                MouseButton::Right,
                                                cx.listener(
                                                    move |this,
                                                          ev: &gpui::MouseDownEvent,
                                                          _,
                                                          cx| {
                                                        cx.stop_propagation();
                                                        this.open_context_menu(
                                                            ev.position,
                                                            menus::ContextMenuTarget::User {
                                                                user: author_for_ctx_av.clone(),
                                                                server_id: ctx_server_id_av.clone(),
                                                            },
                                                            cx,
                                                        );
                                                    },
                                                ),
                                            ),
                                        )
                                    })
                                    .when(is_compact, |row| {
                                        row.child(
                                            div()
                                                .w(px(38.0))
                                                .pt(px(2.0))
                                                .text_right()
                                                .font_family("Adwaita Mono")
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child(ts),
                                        )
                                    })
                                    .child(content_col),
                            )
                    })),
            )
            // typing indicator bar
            .when_some(typing_label, |el, label| {
                el.child(
                    div()
                        .px(px(16.0))
                        .py(px(4.0))
                        .text_xs()
                        .text_color(t.ink_muted)
                        .child(label),
                )
            })
            .when_some(self.replying_to.clone(), |el, target| {
                let resolved = self
                    .resolved_message_text(&target)
                    .unwrap_or_else(|| target.content.clone());
                let preview = Self::truncate_preview(&resolved, 60);
                el.child(
                    div()
                        .px(px(14.0))
                        .py(px(6.0))
                        .bg(t.surface_1)
                        .border_t_1()
                        .border_color(t.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(assets::icon("reply", 12.0, t.ink_muted.into()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .child(format!(
                                            "Replying to {}: {}",
                                            target.author.display_name, preview
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .p(px(2.0))
                                
                                .hover(|s| s.bg(t.surface_3))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.replying_to = None;
                                        cx.notify();
                                    }),
                                )
                                .child(assets::icon("x", 13.0, t.ink_muted.into())),
                        ),
                )
            })
            .when(is_editing, |el| {
                el.child(
                    div()
                        .px(px(14.0))
                        .py(px(6.0))
                        .bg(t.primary_soft)
                        .border_t_1()
                        .border_color(t.primary)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.ink)
                                .child("Editing message — press Enter to save or Esc to cancel"),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                
                                .bg(t.surface_3)
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .text_xs()
                                .text_color(t.ink)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.cancel_composer_mode(cx);
                                    }),
                                )
                                .child(assets::icon("x", 11.0, t.ink.into()))
                                .child("Cancel"),
                        ),
                )
            })
            .child(self.render_composer_ecosystem_popups(cx))
            .when(!self.pending_attachments.is_empty(), |el| {
                el.child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .bg(t.surface_1)
                        .border_t_1()
                        .border_color(t.border)
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(self.pending_attachments.iter().enumerate().map(|(idx, att)| {
                            div()
                                .px(px(8.0))
                                .py(px(4.0))
                                
                                .bg(t.surface_3)
                                .border_1()
                                .border_color(t.border_strong)
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_xs()
                                .text_color(t.ink)
                                .child(assets::icon("paperclip", 12.0, t.ink_muted.into()))
                                .child(format!("{} ({})", att.filename, format_bytes(att.size)))
                                .child(
                                    div()
                                        .p(px(1.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                if idx < this.pending_attachments.len() {
                                                    this.pending_attachments.remove(idx);
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child(assets::icon("x", 12.0, t.ink_muted.into())),
                                )
                        })),
                )
            })
            .when_some(self.picker_open, |el, tab| {
                el.child(self.render_emoji_gif_picker(tab, cx))
            })
            // composer bar
            .child(if let Some(rec) = &self.voice_recorder {
                let elapsed = picker::format_duration_mmss(rec.elapsed_secs());
                div()
                    .p(px(12.0))
                    .border_t_1()
                    .border_color(t.danger)
                    .bg(t.surface_1)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().size(px(10.0)).rounded_full().bg(t.danger))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.danger)
                                    .child("RECORDING VOICE MESSAGE"),
                            )
                            .child(
                                div()
                                    .font_family("Adwaita Mono")
                                    .text_xs()
                                    .text_color(t.ink)
                                    .child(elapsed),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .h(px(34.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .hover(|s| s.bg(t.surface_4))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.cancel_voice_recording(cx);
                                        }),
                                    )
                                    .child(assets::icon("trash-2", 13.0, t.danger.into()))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .h(px(34.0))
                                    .bg(t.primary)
                                    .text_color(t.ink_on_primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.send_voice_recording(cx);
                                        }),
                                    )
                                    .child(assets::icon("send", 13.0, t.ink_on_primary.into()))
                                    .child("Send Voice"),
                            ),
                    )
            } else {
                let picker_active = self.picker_open.is_some();
                div()
                    .p(px(12.0))
                    .border_t_1()
                    .border_color(t.border)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .size(px(36.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .hover(|s| s.bg(t.surface_4))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.pick_local_attachment(cx)),
                            )
                            .child(assets::icon("paperclip", 15.0, t.ink.into())),
                    )
                    .child(div().flex_1().child(self.composer_input.clone()))
                    .child(
                        div()
                            .size(px(36.0))
                            .bg(if picker_active {
                                t.primary
                            } else {
                                t.surface_3
                            })
                            .border_1()
                            .border_color(if picker_active {
                                t.primary
                            } else {
                                t.border_strong
                            })
                            .hover(|s| {
                                s.bg(if picker_active {
                                    t.primary
                                } else {
                                    t.surface_4
                                })
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.toggle_picker(picker::PickerTab::Emoji, cx);
                                }),
                            )
                            .child(assets::icon(
                                "smile",
                                15.0,
                                if picker_active {
                                    t.ink_on_primary.into()
                                } else {
                                    t.ink.into()
                                },
                            )),
                    )
                    .child(
                        div()
                            .size(px(36.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .hover(|s| s.bg(t.surface_4))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.start_voice_recording(cx);
                                }),
                            )
                            .child(assets::icon(
                                "mic",
                                15.0,
                                if self.voice_sending {
                                    t.primary.into()
                                } else {
                                    t.ink.into()
                                },
                            )),
                    )
                    .child(
                        div()
                            .px(px(14.0))
                            .h(px(36.0))
                            .bg(t.primary)
                            .text_color(t.ink_on_primary)
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.submit_composer(cx)),
                            )
                            .child(assets::icon("send", 14.0, t.ink_on_primary.into()))
                            .child(if is_editing { "Save" } else { "Send" }),
                    )
            })
    }

    fn render_composer_ecosystem_popups(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let draft = self.composer_input.read(cx).value().to_string();
        let calc = if self.config.orangcalc_popup {
            evaluate_orang_calc(&draft).filter(|r| {
                self.dismissed_orangcalc.as_deref() != Some(r.display_expr.as_str())
            })
        } else {
            None
        };
        let insta = if self.config.instadownload_popup {
            extract_instagram_url(&draft)
                .filter(|u| self.dismissed_instadownload.as_deref() != Some(u.as_str()))
        } else {
            None
        };
        let orangmove_key = if self.config.orangmove_popup {
            self.pending_attachments
                .iter()
                .find(|a| a.is_orangmove || a.size >= ORANGMOVE_THRESHOLD_BYTES || a.expires_at.is_some())
                .map(|a| format!("{}:{}", a.filename, a.size))
                .filter(|k| self.dismissed_orangmove.as_deref() != Some(k.as_str()))
        } else {
            None
        };
        let chess = if self.config.orangmate_embeds {
            detect_chess_game(&draft)
                .filter(|k| self.dismissed_orangmate.as_deref() != Some(k.as_str()))
        } else {
            None
        };

        div()
            .flex()
            .flex_col()
            .when_some(calc, |el, res| {
                let expr_ins = res.display_expr.clone();
                let res_ins = res.result.clone();
                let expr_dis = res.display_expr.clone();
                el.child(
                    div()
                        .mx(px(12.0))
                        .mb(px(6.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border_strong)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(assets::icon("calculator", 14.0, t.ink_secondary.into()))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.ink)
                                        .child(format!(
                                            "OrangCalc calculated: {} = {}",
                                            res.display_expr, res.result
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        
                                        .bg(t.primary)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink_on_primary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.insert_orangcalc_result(
                                                    &expr_ins,
                                                    &res_ins,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("Insert"),
                                )
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                if let Err(e) = platform::open_external_url(
                                                    ORANGCALC_LEARN_URL,
                                                ) {
                                                    this.status_banner = Some(e);
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child("Learn more"),
                                )
                                .child(
                                    div()
                                        .p(px(4.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.dismissed_orangcalc =
                                                    Some(expr_dis.clone());
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon("x", 13.0, t.ink_muted.into())),
                                ),
                        ),
                )
            })
            .when_some(insta, |el, url| {
                let url_yes = url.clone();
                let url_dis = url;
                el.child(
                    div()
                        .mx(px(12.0))
                        .mb(px(6.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border_strong)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(assets::icon("download", 14.0, t.ink_secondary.into()))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.ink)
                                        .child("Do you want to convert this Instagram video to a normal video without tracking and end credits?"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        
                                        .bg(t.primary)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink_on_primary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.convert_instadownload_url(
                                                    url_yes.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(if self.instadownload_busy {
                                            "Converting..."
                                        } else {
                                            "Yes"
                                        }),
                                )
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                if let Err(e) = platform::open_external_url(
                                                    INSTADOWNLOAD_LEARN_URL,
                                                ) {
                                                    this.status_banner = Some(e);
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child("Learn more"),
                                )
                                .child(
                                    div()
                                        .p(px(4.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.dismissed_instadownload =
                                                    Some(url_dis.clone());
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon("x", 13.0, t.ink_muted.into())),
                                ),
                        ),
                )
            })
            .when_some(orangmove_key, |el, key| {
                el.child(
                    div()
                        .mx(px(12.0))
                        .mb(px(6.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border_strong)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(assets::icon("external-link", 14.0, t.ink_secondary.into()))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.ink)
                                        .child("Large file transfer — This was made into reality by OrangMove service!"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        
                                        .bg(t.primary)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink_on_primary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                if let Err(e) =
                                                    platform::open_external_url(ORANGMOVE_URL)
                                                {
                                                    this.status_banner = Some(e);
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child("Learn more"),
                                )
                                .child(
                                    div()
                                        .p(px(4.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.dismissed_orangmove = Some(key.clone());
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon("x", 13.0, t.ink_muted.into())),
                                ),
                        ),
                )
            })
            .when_some(chess, |el, key| {
                el.child(
                    div()
                        .mx(px(12.0))
                        .mb(px(6.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border_strong)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(assets::icon("chess", 14.0, t.ink.into()))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.ink)
                                        .child("Chess game detected — Analyze in OrangMate"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        
                                        .bg(t.primary)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink_on_primary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                if let Err(e) =
                                                    platform::open_external_url(ORANGMATE_URL)
                                                {
                                                    this.status_banner = Some(e);
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child("Open OrangMate"),
                                )
                                .child(
                                    div()
                                        .p(px(4.0))
                                        
                                        .hover(|s| s.bg(t.surface_3))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.dismissed_orangmate = Some(key.clone());
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon("x", 13.0, t.ink_muted.into())),
                                ),
                        ),
                )
            })
    }

    fn render_pins_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        div()
            .p(px(12.0))
            .bg(t.surface_1)
            .border_b_1()
            .border_color(t.border_strong)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink)
                            .child(format!("PINNED MESSAGES ({})", self.pinned_messages.len())),
                    )
                    .child(
                        div()
                            .p(px(4.0))
                            
                            .hover(|s| s.bg(t.surface_3))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.pins_open = false;
                                    cx.notify();
                                }),
                            )
                            .child(assets::icon("x", 13.0, t.ink_muted.into())),
                    ),
            )
            .when(self.pins_loading, |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(t.ink_muted)
                        .child("Loading pinned messages..."),
                )
            })
            .when(!self.pins_loading && self.pinned_messages.is_empty(), |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(t.ink_muted)
                        .child("No pinned messages in this channel."),
                )
            })
            .when(!self.pins_loading && !self.pinned_messages.is_empty(), |el| {
                el.child(
                    div()
                        .id("pins-scroll")
                        .max_h(px(210.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .children(self.pinned_messages.iter().map(|m| {
                            let ch = m.channel_id.clone();
                            let mid = m.id.clone();
                            let ts = m
                                .created_at
                                .get(0..16)
                                .unwrap_or(&m.created_at)
                                .replace('T', " ");
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                
                                .bg(t.surface_2)
                                .border_1()
                                .border_color(t.border)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink)
                                                        .child(m.author.display_name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child(ts),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_secondary)
                                                .child(
                                                    self.resolved_message_text(m)
                                                        .unwrap_or_else(|| {
                                                            if m.is_encrypted() {
                                                                "Encrypted message".into()
                                                            } else {
                                                                m.content.clone()
                                                            }
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        
                                        .bg(t.surface_3)
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.toggle_pin_message(
                                                    ch.clone(),
                                                    mid.clone(),
                                                    true,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("Unpin"),
                                )
                        })),
                )
            })
    }

    fn render_modal(&mut self, modal: WorkspaceModal, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let backdrop = hsla(0.0, 0.0, 0.0, 0.62);

        let card = match modal {
            WorkspaceModal::NewDm { group_mode, add_to_channel_id, selected_ids } =>
                self.render_new_dm(group_mode, add_to_channel_id.as_deref(), &selected_ids, cx).into_any_element(),
            WorkspaceModal::ConversationDetails(cid) => self.render_conversation_details(&cid, cx).into_any_element(),
            WorkspaceModal::LeaveGroup(cid) => self.render_leave_group(cid, cx).into_any_element(),
            WorkspaceModal::AddServer { tab } => {
                let is_create = tab == AddServerTab::Create;
                div()
                    .w(px(420.0))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child("Add a Server"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    // tabs
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .p(px(4.0))
                            
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border)
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(6.0))
                                    
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_center()
                                    .cursor_pointer()
                                    .bg(if is_create { t.surface_4 } else { t.surface_1 })
                                    .text_color(if is_create { t.ink } else { t.ink_secondary })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.open_add_server_modal(AddServerTab::Create, cx);
                                        }),
                                    )
                                    .child("Create Server"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(6.0))
                                    
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_center()
                                    .cursor_pointer()
                                    .bg(if !is_create { t.surface_4 } else { t.surface_1 })
                                    .text_color(if !is_create { t.ink } else { t.ink_secondary })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.open_add_server_modal(AddServerTab::Join, cx);
                                        }),
                                    )
                                    .child("Join via Invite"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .child(if is_create {
                                        "Server Name"
                                    } else {
                                        "Invite Code or Link"
                                    }),
                            )
                            .child(self.modal_primary_input.clone()),
                    )
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.surface_3)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.submit_modal(cx)),
                                    )
                                    .child(if self.modal_busy {
                                        "Working..."
                                    } else if is_create {
                                        "Create Server"
                                    } else {
                                        "Join Server"
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::CreateChannel {
                server_id,
                kind,
                parent_category_id,
            } => {
                let is_text = kind == "text";
                let is_voice = kind == "voice";
                let is_category = kind == "category";
                let sid_text = server_id.clone();
                let sid_voice = server_id.clone();
                let sid_cat = server_id.clone();
                let cur_parent_t = parent_category_id.clone();
                let cur_parent_v = parent_category_id.clone();
                let categories: Vec<(String, String)> = self
                    .server_details
                    .get(&server_id)
                    .map(|d| {
                        d.channels
                            .iter()
                            .filter(|c| c.kind == "category")
                            .map(|c| {
                                (
                                    c.id.clone(),
                                    c.name.clone().unwrap_or_else(|| "Category".into()),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                div()
                    .w(px(460.0))
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child(if is_category {
                                        "Create Category"
                                    } else {
                                        "Create Channel"
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(7.0))
                                    .border_1()
                                    .border_color(if is_text { t.primary } else { t.border })
                                    .bg(if is_text { t.primary_soft } else { t.surface_1 })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.modal_primary_input.update(cx, |i, cx| {
                                                i.set_placeholder("channel-name", cx);
                                            });
                                            this.active_modal =
                                                Some(WorkspaceModal::CreateChannel {
                                                    server_id: sid_text.clone(),
                                                    kind: "text".into(),
                                                    parent_category_id: cur_parent_t.clone(),
                                                });
                                            cx.notify();
                                        }),
                                    )
                                    .child(assets::icon("hash", 13.0, t.ink.into()))
                                    .child("Text Channel"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(7.0))
                                    .border_1()
                                    .border_color(if is_voice { t.primary } else { t.border })
                                    .bg(if is_voice { t.primary_soft } else { t.surface_1 })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.modal_primary_input.update(cx, |i, cx| {
                                                i.set_placeholder("voice-channel", cx);
                                            });
                                            this.active_modal =
                                                Some(WorkspaceModal::CreateChannel {
                                                    server_id: sid_voice.clone(),
                                                    kind: "voice".into(),
                                                    parent_category_id: cur_parent_v.clone(),
                                                });
                                            cx.notify();
                                        }),
                                    )
                                    .child(assets::icon("volume-2", 13.0, t.ink.into()))
                                    .child("Voice Channel"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(7.0))
                                    .border_1()
                                    .border_color(if is_category { t.primary } else { t.border })
                                    .bg(if is_category {
                                        t.primary_soft
                                    } else {
                                        t.surface_1
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.modal_primary_input.update(cx, |i, cx| {
                                                i.set_placeholder("Category Name", cx);
                                            });
                                            this.active_modal =
                                                Some(WorkspaceModal::CreateChannel {
                                                    server_id: sid_cat.clone(),
                                                    kind: "category".into(),
                                                    parent_category_id: None,
                                                });
                                            cx.notify();
                                        }),
                                    )
                                    .child(assets::icon("folder", 13.0, t.ink.into()))
                                    .child("Category"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .child(if is_category {
                                        "Category Name"
                                    } else {
                                        "Channel Name"
                                    }),
                            )
                            .child(self.modal_primary_input.clone()),
                    )
                    .when(!is_category, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .child("Topic (optional)"),
                                )
                                .child(self.modal_secondary_input.clone()),
                        )
                    })
                    .when(!is_category && !categories.is_empty(), |el| {
                        let sid_p0 = server_id.clone();
                        let kind_p0 = kind.clone();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .child("Parent Category (optional)"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(5.0))
                                        .child({
                                            let none_sel = parent_category_id.is_none();
                                            div()
                                                .px(px(8.0))
                                                .py(px(4.0))
                                                .bg(if none_sel {
                                                    t.primary
                                                } else {
                                                    t.surface_3
                                                })
                                                .border_1()
                                                .border_color(if none_sel {
                                                    t.primary
                                                } else {
                                                    t.border
                                                })
                                                .text_xs()
                                                .text_color(if none_sel {
                                                    t.ink_on_primary
                                                } else {
                                                    t.ink_secondary
                                                })
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.active_modal =
                                                            Some(WorkspaceModal::CreateChannel {
                                                                server_id: sid_p0.clone(),
                                                                kind: kind_p0.clone(),
                                                                parent_category_id: None,
                                                            });
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("None")
                                        })
                                        .children(categories.into_iter().map(|(cat_id, cat_name)| {
                                            let active =
                                                parent_category_id.as_deref() == Some(cat_id.as_str());
                                            let sid_p = server_id.clone();
                                            let kind_p = kind.clone();
                                            div()
                                                .px(px(8.0))
                                                .py(px(4.0))
                                                .bg(if active { t.primary } else { t.surface_3 })
                                                .border_1()
                                                .border_color(if active {
                                                    t.primary
                                                } else {
                                                    t.border
                                                })
                                                .text_xs()
                                                .text_color(if active {
                                                    t.ink_on_primary
                                                } else {
                                                    t.ink
                                                })
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.active_modal =
                                                            Some(WorkspaceModal::CreateChannel {
                                                                server_id: sid_p.clone(),
                                                                kind: kind_p.clone(),
                                                                parent_category_id: Some(
                                                                    cat_id.clone(),
                                                                ),
                                                            });
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(cat_name)
                                        })),
                                ),
                        )
                    })
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .bg(t.surface_3)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.submit_modal(cx)),
                                    )
                                    .child(if self.modal_busy {
                                        "Creating..."
                                    } else if is_category {
                                        "Create Category"
                                    } else {
                                        "Create Channel"
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::EditChannel { .. } => {
                div()
                    .w(px(420.0))
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child("Edit Channel"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(div().text_xs().text_color(t.ink_secondary).child("Name"))
                            .child(self.modal_primary_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .child("Topic (optional)"),
                            )
                            .child(self.modal_secondary_input.clone()),
                    )
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .bg(t.surface_3)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.submit_modal(cx)),
                                    )
                                    .child(if self.modal_busy {
                                        "Saving..."
                                    } else {
                                        "Save Changes"
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::QuickSwitcher => self.render_quick_switcher_modal(cx).into_any_element(),
            WorkspaceModal::CreateInvite {
                server_id,
                invite_url,
                copied,
            } => {
                let copy_url = invite_url.clone();
                div()
                    .w(px(440.0))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child("Invite People"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_secondary)
                            .child("Share this invite link (valid for 7 days):"),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(10.0))
                            
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border)
                            .text_sm()
                            .text_color(t.ink)
                            .child(
                                invite_url
                                    .unwrap_or_else(|| "Generating invite link...".to_string()),
                            ),
                    )
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.surface_3)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.generate_invite(server_id.clone(), cx);
                                        }),
                                    )
                                    .child("Generate New"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .when_some(copy_url, |el, url| {
                                        el.child(
                                            div()
                                                .px(px(14.0))
                                                .py(px(7.0))
                                                
                                                .bg(t.primary)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(url.clone()),
                                                        );
                                                        if let Some(
                                                            WorkspaceModal::CreateInvite {
                                                                copied,
                                                                ..
                                                            },
                                                        ) = &mut this.active_modal
                                                        {
                                                            *copied = true;
                                                        }
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(if copied { "Copied!" } else { "Copy Link" }),
                                        )
                                    })
                                    .child(
                                        div()
                                            .px(px(12.0))
                                            .py(px(7.0))
                                            
                                            .bg(t.surface_3)
                                            .text_xs()
                                            .text_color(t.ink)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                            )
                                            .child("Done"),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::CommunityTag {
                tag,
                preview,
                loading,
                joining,
            } => {
                let server_id = tag.server_id.clone();
                let already_member = self.servers.iter().any(|s| s.id == server_id)
                    || preview.as_ref().and_then(|p| p.is_member) == Some(true);
                let server_name = preview
                    .as_ref()
                    .map(|p| p.server_name.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        if tag.server_name.is_empty() {
                            "Community Server"
                        } else {
                            tag.server_name.as_str()
                        }
                    })
                    .to_string();
                let tag_text = preview
                    .as_ref()
                    .and_then(|p| p.tag.clone())
                    .unwrap_or_else(|| tag.tag.clone());
                let icon_slug = preview
                    .as_ref()
                    .and_then(|p| p.icon.clone())
                    .unwrap_or_else(|| tag.icon.clone());
                let tag_icon_name = assets::community_tag_icon_name(&icon_slug);
                let tag_col: Rgba = preview
                    .as_ref()
                    .and_then(|p| p.color)
                    .or(tag.color)
                    .map(rgb)
                    .unwrap_or_else(|| t.ink.into());
                let desc = preview.as_ref().and_then(|p| p.description.clone());
                let member_count = preview.as_ref().and_then(|p| p.member_count);
                let open_sid = server_id.clone();
                let join_sid = server_id;

                div()
                    .w(px(420.0))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .bg(t.surface_3)
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child(assets::icon(tag_icon_name, 12.0, tag_col))
                                            .child(tag_text),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink)
                                            .child(server_name),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    .when(loading, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Loading community tag details..."),
                        )
                    })
                    .when_some(desc.filter(|d| !d.trim().is_empty()), |el, d| {
                        el.child(div().text_xs().text_color(t.ink_secondary).child(d))
                    })
                    .when_some(member_count, |el, count| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child(format!("{count} members")),
                        )
                    })
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Close"),
                            )
                            .child(if already_member {
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.active_modal = None;
                                            this.select_server(open_sid.clone(), cx);
                                        }),
                                    )
                                    .child("Open Server")
                            } else {
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.join_community_tag_server(join_sid.clone(), cx);
                                        }),
                                    )
                                    .child(if joining { "Joining..." } else { "Join Server" })
                            }),
                    )
                    .into_any_element()
            }
            WorkspaceModal::RoleSettings {
                server_id,
                selected_role_id,
                draft_permissions,
                draft_icon,
                saved_notice,
            } => {
                let mut roles = self
                    .server_details
                    .get(&server_id)
                    .map(|d| d.roles.clone())
                    .unwrap_or_default();
                roles.sort_by(|a, b| b.position.cmp(&a.position));
                let selected_role_name = roles
                    .iter()
                    .find(|r| r.id == selected_role_id)
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| "Role".into());
                let all_bits: u64 = PERMISSION_DEFS.iter().fold(0u64, |acc, (bit, _, _)| acc | *bit);

                div()
                    .w(px(760.0))
                    .max_h(px(620.0))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child("Role Icons & Permissions"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(14.0))
                            .h(px(450.0))
                            // left role list
                            .child(
                                div()
                                    .id("role-settings-list")
                                    .w(px(190.0))
                                    .h_full()
                                    .overflow_y_scroll()
                                    .bg(t.surface_1)
                                    .border_1()
                                    .border_color(t.border)
                                    .p(px(8.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .children(roles.into_iter().map(|r| {
                                        let active = r.id == selected_role_id;
                                        let sid = server_id.clone();
                                        let rid = r.id.clone();
                                        let icon_id =
                                            r.icon.as_deref().and_then(normalize_role_icon_id);
                                        let icon_col: Rgba = if r.color != 0 {
                                            rgb(r.color)
                                        } else {
                                            t.ink.into()
                                        };
                                        div()
                                            .px(px(8.0))
                                            .py(px(6.0))
                                            
                                            .bg(if active { t.surface_3 } else { t.surface_1 })
                                            .border_1()
                                            .border_color(if active {
                                                t.primary
                                            } else {
                                                t.surface_1
                                            })
                                            .text_xs()
                                            .text_color(if active { t.ink } else { t.ink_secondary })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.select_role_in_modal(
                                                        &sid,
                                                        rid.clone(),
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .when_some(icon_id, |row, slug| {
                                                row.child(assets::icon(
                                                    assets::role_icon_name(&slug),
                                                    12.0,
                                                    icon_col,
                                                ))
                                            })
                                            .child(r.name)
                                    })),
                            )
                            .child(
                                div()
                                    .id("role-settings-editor")
                                    .flex_1()
                                    .h_full()
                                    .overflow_y_scroll()
                                    .bg(t.surface_1)
                                    .border_1()
                                    .border_color(t.border)
                                    .p(px(12.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink)
                                                    .child(selected_role_name),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border_strong)
                                                            .text_xs()
                                                            .text_color(t.ink)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    if let Some(
                                                                        WorkspaceModal::RoleSettings {
                                                                            draft_permissions,
                                                                            saved_notice,
                                                                            ..
                                                                        },
                                                                    ) = &mut this.active_modal
                                                                    {
                                                                        *draft_permissions = all_bits;
                                                                        *saved_notice = None;
                                                                    }
                                                                    cx.notify();
                                                                }),
                                                            )
                                                            .child("Turn All On"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border_strong)
                                                            .text_xs()
                                                            .text_color(t.ink_secondary)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(|this, _, _, cx| {
                                                                    if let Some(
                                                                        WorkspaceModal::RoleSettings {
                                                                            draft_permissions,
                                                                            saved_notice,
                                                                            ..
                                                                        },
                                                                    ) = &mut this.active_modal
                                                                    {
                                                                        *draft_permissions = 0;
                                                                        *saved_notice = None;
                                                                    }
                                                                    cx.notify();
                                                                }),
                                                            )
                                                            .child("Turn All Off"),
                                                    ),
                                            ),
                                    )
                                    // role icon selector
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.ink_muted)
                                                    .child("ROLE ICON"),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .gap(px(6.0))
                                                    .child({
                                                        let none_active = draft_icon
                                                            .as_deref()
                                                            .is_none_or(|s| s.is_empty());
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(if none_active {
                                                                t.primary
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if none_active {
                                                                t.primary
                                                            } else {
                                                                t.border
                                                            })
                                                            .text_xs()
                                                            .text_color(if none_active {
                                                                t.ink_on_primary
                                                            } else {
                                                                t.ink_secondary
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(|this, _, _, cx| {
                                                                    if let Some(
                                                                        WorkspaceModal::RoleSettings {
                                                                            draft_icon,
                                                                            saved_notice,
                                                                            ..
                                                                        },
                                                                    ) = &mut this.active_modal
                                                                    {
                                                                        *draft_icon = None;
                                                                        *saved_notice = None;
                                                                    }
                                                                    cx.notify();
                                                                }),
                                                            )
                                                            .child("None")
                                                    })
                                                    .children(ALL_ROLE_ICONS.iter().map(|slug| {
                                                        let active =
                                                            draft_icon.as_deref() == Some(*slug);
                                                        let slug_s = (*slug).to_string();
                                                        let icon_fg: Rgba = if active {
                                                            t.ink_on_primary.into()
                                                        } else {
                                                            t.ink.into()
                                                        };
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(if active {
                                                                t.primary
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if active {
                                                                t.primary
                                                            } else {
                                                                t.border
                                                            })
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .text_xs()
                                                            .text_color(if active {
                                                                t.ink_on_primary
                                                            } else {
                                                                t.ink
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::RoleSettings {
                                                                                draft_icon,
                                                                                saved_notice,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *draft_icon =
                                                                                Some(slug_s.clone());
                                                                            *saved_notice = None;
                                                                        }
                                                                        cx.notify();
                                                                    },
                                                                ),
                                                            )
                                                            .child(assets::icon(
                                                                assets::role_icon_name(slug),
                                                                12.0,
                                                                icon_fg,
                                                            ))
                                                            .child(*slug)
                                                    })),
                                            ),
                                    )
                                    // permission rows
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.ink_muted)
                                                    .child("PERMISSIONS"),
                                            )
                                            .children(PERMISSION_DEFS.iter().map(
                                                |(bit, label, desc)| {
                                                    let enabled = (draft_permissions & *bit) == *bit;
                                                    let b = *bit;
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(7.0))
                                                        
                                                        .bg(t.surface_2)
                                                        .border_1()
                                                        .border_color(t.border)
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(1.0))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            gpui::FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(t.ink)
                                                                        .child(*label),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(t.ink_muted)
                                                                        .child(*desc),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(4.0))
                                                                .child(
                                                                    div()
                                                                        .px(px(8.0))
                                                                        .py(px(4.0))
                                                                        
                                                                        .bg(if enabled {
                                                                            t.primary
                                                                        } else {
                                                                            t.surface_3
                                                                        })
                                                                        .border_1()
                                                                        .border_color(if enabled {
                                                                            t.primary
                                                                        } else {
                                                                            t.border_strong
                                                                        })
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            gpui::FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(if enabled {
                                                                            t.ink_on_primary
                                                                        } else {
                                                                            t.ink_secondary
                                                                        })
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(
                                                                                move |this, _, _, cx| {
                                                                                    if let Some(
                                                                                        WorkspaceModal::RoleSettings {
                                                                                            draft_permissions,
                                                                                            saved_notice,
                                                                                            ..
                                                                                        },
                                                                                    ) = &mut this.active_modal
                                                                                    {
                                                                                        *draft_permissions |= b;
                                                                                        *saved_notice = None;
                                                                                    }
                                                                                    cx.notify();
                                                                                },
                                                                            ),
                                                                        )
                                                                        .child("Turn On"),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px(px(8.0))
                                                                        .py(px(4.0))
                                                                        
                                                                        .bg(if !enabled {
                                                                            t.primary
                                                                        } else {
                                                                            t.surface_3
                                                                        })
                                                                        .border_1()
                                                                        .border_color(if !enabled {
                                                                            t.primary
                                                                        } else {
                                                                            t.border_strong
                                                                        })
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            gpui::FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(if !enabled {
                                                                            t.ink_on_primary
                                                                        } else {
                                                                            t.ink_secondary
                                                                        })
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(
                                                                                move |this, _, _, cx| {
                                                                                    if let Some(
                                                                                        WorkspaceModal::RoleSettings {
                                                                                            draft_permissions,
                                                                                            saved_notice,
                                                                                            ..
                                                                                        },
                                                                                    ) = &mut this.active_modal
                                                                                    {
                                                                                        *draft_permissions &= !b;
                                                                                        *saved_notice = None;
                                                                                    }
                                                                                    cx.notify();
                                                                                },
                                                                            ),
                                                                        )
                                                                        .child("Turn Off"),
                                                                ),
                                                        )
                                                },
                                            )),
                                    ),
                            ),
                    )
                    .when_some(saved_notice, |el, msg| {
                        el.child(div().text_xs().text_color(t.success).child(msg))
                    })
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Close"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.save_role_settings(cx)),
                                    )
                                    .child(if self.modal_busy {
                                        "Saving..."
                                    } else {
                                        "Save Role"
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::ChannelPermissions {
                server_id,
                channel_name,
                selected_role_id,
                overwrites,
                draft_allow,
                draft_deny,
                loading,
                saved_notice,
                ..
            } => {
                let mut roles = self
                    .server_details
                    .get(&server_id)
                    .map(|d| d.roles.clone())
                    .unwrap_or_default();
                roles.sort_by(|a, b| b.position.cmp(&a.position));
                let ow_snapshot = overwrites;

                div()
                    .w(px(760.0))
                    .max_h(px(620.0))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child(format!("Channel Permissions — {channel_name}")),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(14.0))
                            .h(px(450.0))
                            .child(
                                div()
                                    .id("ch-perm-roles")
                                    .w(px(190.0))
                                    .h_full()
                                    .overflow_y_scroll()
                                    .bg(t.surface_1)
                                    .border_1()
                                    .border_color(t.border)
                                    .p(px(8.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .children(roles.into_iter().map(|r| {
                                        let active = r.id == selected_role_id;
                                        let rid = r.id.clone();
                                        let ows = ow_snapshot.clone();
                                        let icon_id =
                                            r.icon.as_deref().and_then(normalize_role_icon_id);
                                        let icon_col: Rgba = if r.color != 0 {
                                            rgb(r.color)
                                        } else {
                                            t.ink.into()
                                        };
                                        div()
                                            .px(px(8.0))
                                            .py(px(6.0))
                                            
                                            .bg(if active { t.surface_3 } else { t.surface_1 })
                                            .border_1()
                                            .border_color(if active {
                                                t.primary
                                            } else {
                                                t.surface_1
                                            })
                                            .text_xs()
                                            .text_color(if active { t.ink } else { t.ink_secondary })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    if let Some(
                                                        WorkspaceModal::ChannelPermissions {
                                                            selected_role_id,
                                                            draft_allow,
                                                            draft_deny,
                                                            saved_notice,
                                                            ..
                                                        },
                                                    ) = &mut this.active_modal
                                                    {
                                                        *selected_role_id = rid.clone();
                                                        if let Some(ow) = ows
                                                            .iter()
                                                            .find(|o| o.target_id == rid)
                                                        {
                                                            *draft_allow =
                                                                parse_permissions(&ow.allow);
                                                            *draft_deny =
                                                                parse_permissions(&ow.deny);
                                                        } else {
                                                            *draft_allow = 0;
                                                            *draft_deny = 0;
                                                        }
                                                        *saved_notice = None;
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .when_some(icon_id, |row, slug| {
                                                row.child(assets::icon(
                                                    assets::role_icon_name(&slug),
                                                    12.0,
                                                    icon_col,
                                                ))
                                            })
                                            .child(r.name)
                                    })),
                            )
                            .child(
                                div()
                                    .id("ch-perm-list")
                                    .flex_1()
                                    .h_full()
                                    .overflow_y_scroll()
                                    .bg(t.surface_1)
                                    .border_1()
                                    .border_color(t.border)
                                    .p(px(12.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .when(loading, |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child("Loading channel overrides..."),
                                        )
                                    })
                                    .children(PERMISSION_DEFS.iter().map(|(bit, label, desc)| {
                                        let is_allow = (draft_allow & *bit) == *bit;
                                        let is_deny = (draft_deny & *bit) == *bit;
                                        let is_neutral = !is_allow && !is_deny;
                                        let b = *bit;
                                        div()
                                            .px(px(10.0))
                                            .py(px(7.0))
                                            
                                            .bg(t.surface_2)
                                            .border_1()
                                            .border_color(t.border)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(1.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::MEDIUM)
                                                            .text_color(t.ink)
                                                            .child(*label),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .child(*desc),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .child(
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(if is_allow {
                                                                t.primary
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if is_allow {
                                                                t.primary
                                                            } else {
                                                                t.border_strong
                                                            })
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(if is_allow {
                                                                t.ink_on_primary
                                                            } else {
                                                                t.ink_secondary
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ChannelPermissions {
                                                                                draft_allow,
                                                                                draft_deny,
                                                                                saved_notice,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *draft_allow |= b;
                                                                            *draft_deny &= !b;
                                                                            *saved_notice = None;
                                                                        }
                                                                        cx.notify();
                                                                    },
                                                                ),
                                                            )
                                                            .child("Turn On"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(7.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(if is_neutral {
                                                                t.surface_4
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if is_neutral {
                                                                t.border_strong
                                                            } else {
                                                                t.border
                                                            })
                                                            .text_xs()
                                                            .text_color(if is_neutral {
                                                                t.ink
                                                            } else {
                                                                t.ink_muted
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ChannelPermissions {
                                                                                draft_allow,
                                                                                draft_deny,
                                                                                saved_notice,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *draft_allow &= !b;
                                                                            *draft_deny &= !b;
                                                                            *saved_notice = None;
                                                                        }
                                                                        cx.notify();
                                                                    },
                                                                ),
                                                            )
                                                            .child("Default"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            
                                                            .bg(if is_deny {
                                                                t.primary
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if is_deny {
                                                                t.primary
                                                            } else {
                                                                t.border_strong
                                                            })
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(if is_deny {
                                                                t.ink_on_primary
                                                            } else {
                                                                t.ink_secondary
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ChannelPermissions {
                                                                                draft_allow,
                                                                                draft_deny,
                                                                                saved_notice,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *draft_deny |= b;
                                                                            *draft_allow &= !b;
                                                                            *saved_notice = None;
                                                                        }
                                                                        cx.notify();
                                                                    },
                                                                ),
                                                            )
                                                            .child("Turn Off"),
                                                    ),
                                            )
                                    })),
                            ),
                    )
                    .when_some(saved_notice, |el, msg| {
                        el.child(div().text_xs().text_color(t.success).child(msg))
                    })
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Close"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_channel_permissions(cx);
                                        }),
                                    )
                                    .child(if self.modal_busy {
                                        "Saving..."
                                    } else {
                                        "Save Permissions"
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::ServerSettings {
                server_id,
                tab,
                vanity_code,
                tag_icon,
                tag_color,
                selected_role_id,
                draft_permissions,
                draft_icon,
                draft_role_color,
                draft_role_hoist,
                draft_role_mentionable,
                invites,
                bans,
                expressions,
                permissions,
                audit_logs,
                audit_filter,
                audit_offset,
                audit_has_more,
                tab_loading,
                saved_notice,
            } => {
                let srv = self
                    .server_details
                    .get(&server_id)
                    .map(|d| d.server.clone())
                    .or_else(|| self.servers.iter().find(|s| s.id == server_id).cloned());
                let srv_name = srv
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| "Server".into());
                let srv_icon_url = srv.as_ref().and_then(|s| s.icon_url.clone());
                let srv_banner_url = srv.as_ref().and_then(|s| s.banner_url.clone());
                let srv_default_notif = srv
                    .as_ref()
                    .and_then(|s| s.default_message_notifications.clone())
                    .unwrap_or_else(|| "all".into());
                let is_owner = srv
                    .as_ref()
                    .is_some_and(|s| s.owner_id == self.user.user.id);
                let mut roles = self
                    .server_details
                    .get(&server_id)
                    .map(|d| d.roles.clone())
                    .unwrap_or_default();
                roles.sort_by(|a, b| b.position.cmp(&a.position));
                let selected_role_is_everyone = roles
                    .iter()
                    .find(|r| r.id == selected_role_id)
                    .is_some_and(|r| r.name == "@everyone");
                let all_bits: u64 = PERMISSION_DEFS.iter().fold(0u64, |acc, (b, _, _)| acc | *b);
                let t = t.for_settings();
                let can =
                    |bit: u32| is_owner || permissions & 1 != 0 || permissions & (1_u64 << bit) != 0;
                let tabs = [
                    (ServerSettingsTab::Overview, "Overview", true),
                    (ServerSettingsTab::Notifications, "Notifications", true),
                    (ServerSettingsTab::CommunityTag, "Community Tag", can(1)),
                    (ServerSettingsTab::Roles, "Roles", can(2)),
                    (ServerSettingsTab::Emojis, "Emojis", can(25)),
                    (ServerSettingsTab::Sounds, "Sounds", can(25)),
                    (ServerSettingsTab::Invites, "Invites", can(4)),
                    (ServerSettingsTab::Bans, "Bans", can(6)),
                    (ServerSettingsTab::AuditLog, "Audit Log", can(24)),
                ];
                let base_url = self.api.base_url();
                let sid_inv_create = server_id.clone();

                div()
                    .w(px(780.0))
                    .max_w(gpui::relative(0.96))
                    .h(px(640.0))
                    .max_h(gpui::relative(0.92))
                    .bg(t.surface_0)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child(format!("Server Settings — {srv_name}")),
                            )
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .bg(t.surface_3)
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Close ×"),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .border_b_1()
                                    .border_color(t.border)
                                    .children(
                                        tabs.into_iter().filter(|(_, _, allowed)| *allowed).map(
                                            |(tb, label, _)| {
                                                let active = tab == tb;
                                                div()
                                                    .px(px(10.0))
                                                    .py(px(7.0))
                                                    .bg(if active {
                                                        t.surface_3
                                                    } else {
                                                        t.surface_1
                                                    })
                                                    .border_b_2()
                                                    .border_color(if active {
                                                        t.primary
                                                    } else {
                                                        t.surface_1
                                                    })
                                                    .text_xs()
                                                    .font_weight(if active {
                                                        gpui::FontWeight::SEMIBOLD
                                                    } else {
                                                        gpui::FontWeight::NORMAL
                                                    })
                                                    .text_color(if active {
                                                        t.ink
                                                    } else {
                                                        t.ink_secondary
                                                    })
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.switch_server_settings_tab(tb, cx);
                                                        }),
                                                    )
                                                    .child(label)
                                            },
                                        ),
                                    ),
                            )
                            // tab content
                            .child(
                                div()
                                    .id("server-settings-body")
                                    .flex_1()
                                    .h_full()
                                    .overflow_y_scroll()
                                    .bg(t.surface_1)
                                    .border_1()
                                    .border_color(t.border)
                                    .p(px(14.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.0))
                                    .when(tab == ServerSettingsTab::Overview, |el| {
                                        let vanity_preview = vanity_code
                                            .as_deref()
                                            .filter(|s| !s.is_empty())
                                            .map(|c| format!("{base_url}/invite/{c}"));
                                        let icon_img =
                                            self.cached_image(srv_icon_url.as_deref());
                                        let banner_img =
                                            self.cached_image(srv_banner_url.as_deref());
                                        let sid_icon_up = server_id.clone();
                                        let sid_icon_rm = server_id.clone();
                                        let sid_ban_up = server_id.clone();
                                        let sid_ban_rm = server_id.clone();
                                        let sid_notif_all = server_id.clone();
                                        let sid_notif_men = server_id.clone();
                                        let sid_van_dis = server_id.clone();
                                        let can_manage = can(1);
                                        el.child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(16.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .size(px(56.0))
                                                                .bg(t.surface_3)
                                                                .border_1()
                                                                .border_color(t.border_strong)
                                                                .overflow_hidden()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(if let Some(img_arc) = icon_img {
                                                                    img(img_arc)
                                                                        .size(px(56.0))
                                                                        .object_fit(gpui::ObjectFit::Cover)
                                                                        .into_any_element()
                                                                } else {
                                                                    div()
                                                                        .text_sm()
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(t.ink_secondary)
                                                                        .child(Self::initials(&srv_name))
                                                                        .into_any_element()
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(5.0))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(t.ink_muted)
                                                                        .child("SERVER ICON"),
                                                                )
                                                                .when(can_manage, |col| {
                                                                    col.child(
                                                                        div()
                                                                            .flex()
                                                                            .gap(px(6.0))
                                                                            .child(
                                                                                div()
                                                                                    .px(px(9.0))
                                                                                    .py(px(4.0))
                                                                                    .bg(t.surface_3)
                                                                                    .border_1()
                                                                                    .border_color(t.border_strong)
                                                                                    .hover(|s| s.bg(t.surface_4))
                                                                                    .text_xs()
                                                                                    .text_color(t.ink)
                                                                                    .cursor_pointer()
                                                                                    .on_mouse_down(
                                                                                        MouseButton::Left,
                                                                                        cx.listener(move |this, _, _, cx| {
                                                                                            this.upload_server_image(
                                                                                                sid_icon_up.clone(),
                                                                                                false,
                                                                                                cx,
                                                                                            );
                                                                                        }),
                                                                                    )
                                                                                    .child("Upload Icon"),
                                                                            )
                                                                            .when(srv_icon_url.is_some(), |r| {
                                                                                r.child(
                                                                                    div()
                                                                                        .px(px(9.0))
                                                                                        .py(px(4.0))
                                                                                        .bg(t.surface_2)
                                                                                        .border_1()
                                                                                        .border_color(t.border)
                                                                                        .text_xs()
                                                                                        .text_color(t.danger)
                                                                                        .cursor_pointer()
                                                                                        .on_mouse_down(
                                                                                            MouseButton::Left,
                                                                                            cx.listener(move |this, _, _, cx| {
                                                                                                this.remove_server_image(
                                                                                                    sid_icon_rm.clone(),
                                                                                                    false,
                                                                                                    cx,
                                                                                                );
                                                                                            }),
                                                                                        )
                                                                                        .child("Remove"),
                                                                                )
                                                                            }),
                                                                    )
                                                                }),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(260.0))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .w(px(120.0))
                                                                .h(px(56.0))
                                                                .bg(t.surface_3)
                                                                .border_1()
                                                                .border_color(t.border_strong)
                                                                .overflow_hidden()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(if let Some(img_arc) = banner_img {
                                                                    img(img_arc)
                                                                        .w(px(120.0))
                                                                        .h(px(56.0))
                                                                        .object_fit(gpui::ObjectFit::Cover)
                                                                        .into_any_element()
                                                                } else {
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(t.ink_muted)
                                                                        .child("No banner")
                                                                        .into_any_element()
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(5.0))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(t.ink_muted)
                                                                        .child("SERVER BANNER"),
                                                                )
                                                                .when(can_manage, |col| {
                                                                    col.child(
                                                                        div()
                                                                            .flex()
                                                                            .gap(px(6.0))
                                                                            .child(
                                                                                div()
                                                                                    .px(px(9.0))
                                                                                    .py(px(4.0))
                                                                                    .bg(t.surface_3)
                                                                                    .border_1()
                                                                                    .border_color(t.border_strong)
                                                                                    .hover(|s| s.bg(t.surface_4))
                                                                                    .text_xs()
                                                                                    .text_color(t.ink)
                                                                                    .cursor_pointer()
                                                                                    .on_mouse_down(
                                                                                        MouseButton::Left,
                                                                                        cx.listener(move |this, _, _, cx| {
                                                                                            this.upload_server_image(
                                                                                                sid_ban_up.clone(),
                                                                                                true,
                                                                                                cx,
                                                                                            );
                                                                                        }),
                                                                                    )
                                                                                    .child("Upload Banner"),
                                                                            )
                                                                            .when(srv_banner_url.is_some(), |r| {
                                                                                r.child(
                                                                                    div()
                                                                                        .px(px(9.0))
                                                                                        .py(px(4.0))
                                                                                        .bg(t.surface_2)
                                                                                        .border_1()
                                                                                        .border_color(t.border)
                                                                                        .text_xs()
                                                                                        .text_color(t.danger)
                                                                                        .cursor_pointer()
                                                                                        .on_mouse_down(
                                                                                            MouseButton::Left,
                                                                                            cx.listener(move |this, _, _, cx| {
                                                                                                this.remove_server_image(
                                                                                                    sid_ban_rm.clone(),
                                                                                                    true,
                                                                                                    cx,
                                                                                                );
                                                                                            }),
                                                                                        )
                                                                                        .child("Remove"),
                                                                                )
                                                                            }),
                                                                    )
                                                                }),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("SERVER NAME"),
                                        )
                                        .child(self.modal_primary_input.clone())
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("DESCRIPTION"),
                                        )
                                        .child(self.modal_secondary_input.clone())
                                        .when(can_manage, |ov| {
                                            let is_all = srv_default_notif != "mentions";
                                            ov.child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(5.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(t.ink_muted)
                                                            .child("DEFAULT MESSAGE NOTIFICATIONS"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .gap(px(6.0))
                                                            .child(
                                                                div()
                                                                    .px(px(10.0))
                                                                    .py(px(5.0))
                                                                    .bg(if is_all {
                                                                        t.primary
                                                                    } else {
                                                                        t.surface_3
                                                                    })
                                                                    .border_1()
                                                                    .border_color(if is_all {
                                                                        t.primary
                                                                    } else {
                                                                        t.border
                                                                    })
                                                                    .text_xs()
                                                                    .text_color(if is_all {
                                                                        t.ink_on_primary
                                                                    } else {
                                                                        t.ink
                                                                    })
                                                                    .cursor_pointer()
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        cx.listener(move |this, _, _, cx| {
                                                                            this.save_server_default_notifications(
                                                                                sid_notif_all.clone(),
                                                                                "all".into(),
                                                                                cx,
                                                                            );
                                                                        }),
                                                                    )
                                                                    .child("All Messages"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(px(10.0))
                                                                    .py(px(5.0))
                                                                    .bg(if !is_all {
                                                                        t.primary
                                                                    } else {
                                                                        t.surface_3
                                                                    })
                                                                    .border_1()
                                                                    .border_color(if !is_all {
                                                                        t.primary
                                                                    } else {
                                                                        t.border
                                                                    })
                                                                    .text_xs()
                                                                    .text_color(if !is_all {
                                                                        t.ink_on_primary
                                                                    } else {
                                                                        t.ink
                                                                    })
                                                                    .cursor_pointer()
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        cx.listener(move |this, _, _, cx| {
                                                                            this.save_server_default_notifications(
                                                                                sid_notif_men.clone(),
                                                                                "mentions".into(),
                                                                                cx,
                                                                            );
                                                                        }),
                                                                    )
                                                                    .child("Only @mentions"),
                                                            ),
                                                    ),
                                            )
                                        })
                                        .when(is_owner, |ov| {
                                            ov.child(
                                                div()
                                                    .p(px(10.0))
                                                    .bg(t.surface_2)
                                                    .border_1()
                                                    .border_color(t.border_strong)
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .text_color(t.ink_muted)
                                                                    .child("VANITY INVITE URL"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(px(5.0))
                                                                    .py(px(1.0))
                                                                    .bg(t.primary_soft)
                                                                    .border_1()
                                                                    .border_color(t.primary)
                                                                    .text_xs()
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .text_color(t.primary)
                                                                    .child("PRIVATE BETA"),
                                                            ),
                                                    )
                                                    .when(self.vanity_beta_access, |box_el| {
                                                        box_el
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(6.0))
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .child(self.server_settings_vanity_input.clone()),
                                                                    )
                                                                    .when(vanity_preview.is_some(), |r| {
                                                                        r.child(
                                                                            div()
                                                                                .px(px(10.0))
                                                                                .py(px(6.0))
                                                                                .bg(t.surface_3)
                                                                                .border_1()
                                                                                .border_color(t.border)
                                                                                .text_xs()
                                                                                .text_color(t.danger)
                                                                                .cursor_pointer()
                                                                                .on_mouse_down(
                                                                                    MouseButton::Left,
                                                                                    cx.listener(move |this, _, _, cx| {
                                                                                        this.disable_server_vanity(
                                                                                            sid_van_dis.clone(),
                                                                                            cx,
                                                                                        );
                                                                                    }),
                                                                                )
                                                                                .child("Disable"),
                                                                        )
                                                                    }),
                                                            )
                                                            .when_some(vanity_preview, |ov2, vp| {
                                                                ov2.child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(t.ink_muted)
                                                                        .child(format!("Active: {vp}")),
                                                                )
                                                            })
                                                    })
                                                    .when(!self.vanity_beta_access, |box_el| {
                                                        box_el.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child("Custom vanity invite URLs are currently in Private Beta."),
                                                        )
                                                    }),
                                            )
                                        })
                                        .child(
                                            div().flex().child(
                                                div()
                                                    .px(px(14.0))
                                                    .py(px(7.0))
                                                    .bg(t.primary)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink_on_primary)
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.save_server_overview(cx);
                                                        }),
                                                    )
                                                    .child(if self.modal_busy {
                                                        "Saving..."
                                                    } else {
                                                        "Save Overview"
                                                    }),
                                            ),
                                        )
                                    })
                                    .when(tab == ServerSettingsTab::Notifications, |el| {
                                        let cur_lvl = self.server_notif_level(&server_id);
                                        let is_muted = self.is_server_muted(&server_id);
                                        let sid_m1 = server_id.clone();
                                        let sid_m2 = server_id.clone();
                                        let sid_m3 = server_id.clone();
                                        let sid_un = server_id.clone();
                                        el.child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink)
                                                .child("Your Notification Preferences"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child("Customize which desktop notifications you receive from this server."),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(6.0))
                                                .children(
                                                    [
                                                        ("all", "All Messages"),
                                                        ("mentions", "Only @mentions"),
                                                        ("nothing", "Nothing"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(lvl, label)| {
                                                        let active = cur_lvl == lvl;
                                                        let sid_l = server_id.clone();
                                                        div()
                                                            .px(px(12.0))
                                                            .py(px(6.0))
                                                            .bg(if active {
                                                                t.primary
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if active {
                                                                t.primary
                                                            } else {
                                                                t.border
                                                            })
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::MEDIUM)
                                                            .text_color(if active {
                                                                t.ink_on_primary
                                                            } else {
                                                                t.ink
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.set_server_notification_level(
                                                                        &sid_l, lvl, cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child(label)
                                                    }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .pt(px(6.0))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("MUTE SERVER"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(6.0))
                                                .when(!is_muted, |row| {
                                                    row.child(
                                                        div()
                                                            .px(px(10.0))
                                                            .py(px(6.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border_strong)
                                                            .text_xs()
                                                            .text_color(t.ink)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.set_server_mute_duration(
                                                                        &sid_m1,
                                                                        Some(3600),
                                                                        cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child("Mute 1 Hour"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(10.0))
                                                            .py(px(6.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border_strong)
                                                            .text_xs()
                                                            .text_color(t.ink)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.set_server_mute_duration(
                                                                        &sid_m2,
                                                                        Some(86400),
                                                                        cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child("Mute 24 Hours"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(10.0))
                                                            .py(px(6.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border_strong)
                                                            .text_xs()
                                                            .text_color(t.danger)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.set_server_mute_duration(
                                                                        &sid_m3,
                                                                        Some(0),
                                                                        cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child("Mute Forever"),
                                                    )
                                                })
                                                .when(is_muted, |row| {
                                                    row.child(
                                                        div()
                                                            .px(px(12.0))
                                                            .py(px(6.0))
                                                            .bg(t.primary)
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(t.ink_on_primary)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.set_server_mute_duration(
                                                                        &sid_un, None, cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child("Unmute Server"),
                                                    )
                                                }),
                                        )
                                    })
                                    .when(tab == ServerSettingsTab::CommunityTag, |el| {
                                        let preview_text = self
                                            .server_settings_tag_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_uppercase();
                                        let preview_icon =
                                            assets::community_tag_icon_name(&tag_icon);
                                        el.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child("Preview:"),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(8.0))
                                                        .py(px(3.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(rgb(tag_color))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink)
                                                        .child(assets::icon(
                                                            preview_icon,
                                                            12.0,
                                                            rgb(tag_color),
                                                        ))
                                                        .child(if preview_text.is_empty() {
                                                            "ORNG".to_string()
                                                        } else {
                                                            preview_text
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("TAG TEXT (2-4 CHARACTERS)"),
                                        )
                                        .child(self.server_settings_tag_input.clone())
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("ICON (16 PRESETS)"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(6.0))
                                                .children(COMMUNITY_TAG_ICON_LIST.iter().map(
                                                    |(id, label)| {
                                                        let active = tag_icon == *id;
                                                        let id_s = (*id).to_string();
                                                        let icon_fg: Rgba = if active {
                                                            t.ink_on_primary.into()
                                                        } else {
                                                            t.ink.into()
                                                        };
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(4.0))
                                                            .bg(if active {
                                                                t.primary
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .border_1()
                                                            .border_color(if active {
                                                                t.primary
                                                            } else {
                                                                t.border
                                                            })
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .text_xs()
                                                            .text_color(if active {
                                                                t.ink_on_primary
                                                            } else {
                                                                t.ink
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ServerSettings {
                                                                                tag_icon,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *tag_icon = id_s.clone();
                                                                        }
                                                                        cx.notify();
                                                                    },
                                                                ),
                                                            )
                                                            .child(assets::icon(
                                                                assets::community_tag_icon_name(id),
                                                                12.0,
                                                                icon_fg,
                                                            ))
                                                            .child(*label)
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("COLOR SWATCH (12)"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(8.0))
                                                .children(COMMUNITY_TAG_COLOR_SWATCHES.iter().map(
                                                    |&hex| {
                                                        let active = tag_color == hex;
                                                        div()
                                                            .size(px(26.0))
                                                            .bg(rgb(hex))
                                                            .border_2()
                                                            .border_color(if active {
                                                                t.ink
                                                            } else {
                                                                t.border
                                                            })
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ServerSettings {
                                                                                tag_color,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *tag_color = hex;
                                                                        }
                                                                        cx.notify();
                                                                    },
                                                                ),
                                                            )
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .px(px(14.0))
                                                        .py(px(7.0))
                                                        .bg(t.primary)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.save_server_community_tag(
                                                                    false, cx,
                                                                );
                                                            }),
                                                        )
                                                        .child("Save Community Tag"),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(12.0))
                                                        .py(px(7.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.border)
                                                        .text_xs()
                                                        .text_color(t.danger)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.save_server_community_tag(
                                                                    true, cx,
                                                                );
                                                            }),
                                                        )
                                                        .child("Clear Tag"),
                                                ),
                                        )
                                    })
                                    .when(tab == ServerSettingsTab::Roles, |el| {
                                        let sid_new_role = server_id.clone();
                                        let sid_del_role = server_id.clone();
                                        let rid_del = selected_role_id.clone();
                                        el.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(6.0))
                                                        .children(roles.iter().map(|r| {
                                                            let active = r.id == selected_role_id;
                                                            let rid = r.id.clone();
                                                            let rname = r.name.clone();
                                                            let perms =
                                                                parse_permissions(&r.permissions);
                                                            let ic = r.icon.clone();
                                                            let rcol = r.color;
                                                            let rhoist = r.hoist;
                                                            let rment = r.mentionable;
                                                            let icon_id = r
                                                                .icon
                                                                .as_deref()
                                                                .and_then(normalize_role_icon_id);
                                                            let icon_fg: Rgba = if active {
                                                                t.ink_on_primary.into()
                                                            } else if r.color != 0 {
                                                                rgb(r.color)
                                                            } else {
                                                                t.ink.into()
                                                            };
                                                            div()
                                                                .px(px(8.0))
                                                                .py(px(4.0))
                                                                .bg(if active {
                                                                    t.primary
                                                                } else {
                                                                    t.surface_3
                                                                })
                                                                .border_1()
                                                                .border_color(if active {
                                                                    t.primary
                                                                } else {
                                                                    t.border
                                                                })
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(5.0))
                                                                .text_xs()
                                                                .text_color(if active {
                                                                    t.ink_on_primary
                                                                } else {
                                                                    t.ink
                                                                })
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.role_name_input
                                                                                .update(
                                                                                    cx,
                                                                                    |i, cx| {
                                                                                        i.set_value(
                                                                                            rname
                                                                                                .clone(),
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                            if let Some(
                                                                                WorkspaceModal::ServerSettings {
                                                                                    selected_role_id,
                                                                                    draft_permissions,
                                                                                    draft_icon,
                                                                                    draft_role_color,
                                                                                    draft_role_hoist,
                                                                                    draft_role_mentionable,
                                                                                    saved_notice,
                                                                                    ..
                                                                                },
                                                                            ) = &mut this.active_modal
                                                                            {
                                                                                *selected_role_id =
                                                                                    rid.clone();
                                                                                *draft_permissions =
                                                                                    perms;
                                                                                *draft_icon =
                                                                                    ic.clone();
                                                                                *draft_role_color =
                                                                                    rcol;
                                                                                *draft_role_hoist =
                                                                                    rhoist;
                                                                                *draft_role_mentionable =
                                                                                    rment;
                                                                                *saved_notice =
                                                                                    None;
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    ),
                                                                )
                                                                .when_some(icon_id, |el, slug| {
                                                                    el.child(assets::icon(
                                                                        assets::role_icon_name(
                                                                            &slug,
                                                                        ),
                                                                        12.0,
                                                                        icon_fg,
                                                                    ))
                                                                })
                                                                .child(r.name.clone())
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .px(px(10.0))
                                                                .py(px(5.0))
                                                                .bg(t.primary)
                                                                .text_xs()
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(t.ink_on_primary)
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.create_role_in_settings(
                                                                                sid_new_role.clone(),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ),
                                                                )
                                                                .child("+ New Role"),
                                                        )
                                                        .when(
                                                            !selected_role_id.is_empty()
                                                                && !selected_role_is_everyone,
                                                            |r| {
                                                                r.child(
                                                                    div()
                                                                        .px(px(9.0))
                                                                        .py(px(5.0))
                                                                        .bg(t.surface_3)
                                                                        .border_1()
                                                                        .border_color(t.border)
                                                                        .text_xs()
                                                                        .text_color(t.danger)
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(
                                                                                move |this, _, _, cx| {
                                                                                    this.delete_role_in_settings(
                                                                                        sid_del_role.clone(),
                                                                                        rid_del.clone(),
                                                                                        cx,
                                                                                    );
                                                                                },
                                                                            ),
                                                                        )
                                                                        .child("Delete"),
                                                                )
                                                            },
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .p(px(10.0))
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(t.ink_muted)
                                                        .child("ROLE NAME"),
                                                )
                                                .child(self.role_name_input.clone())
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(t.ink_muted)
                                                        .child("ROLE COLOR"),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(6.0))
                                                        .children(
                                                            server_settings::ROLE_COLOR_SWATCHES
                                                                .iter()
                                                                .map(|&hex| {
                                                                    let active =
                                                                        draft_role_color == hex;
                                                                    div()
                                                                        .size(px(22.0))
                                                                        .bg(if hex == 0 {
                                                                            t.surface_3
                                                                        } else {
                                                                            rgb(hex).into()
                                                                        })
                                                                        .border_2()
                                                                        .border_color(if active {
                                                                            t.ink
                                                                        } else {
                                                                            t.border
                                                                        })
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .text_xs()
                                                                        .text_color(t.ink_muted)
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(
                                                                                move |this, _, _, cx| {
                                                                                    if let Some(
                                                                                        WorkspaceModal::ServerSettings {
                                                                                            draft_role_color,
                                                                                            ..
                                                                                        },
                                                                                    ) = &mut this.active_modal
                                                                                    {
                                                                                        *draft_role_color = hex;
                                                                                    }
                                                                                    cx.notify();
                                                                                },
                                                                            ),
                                                                        )
                                                                        .when(hex == 0, |el| {
                                                                            el.child("×")
                                                                        })
                                                                }),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .px(px(9.0))
                                                                .py(px(4.0))
                                                                .bg(if draft_role_hoist {
                                                                    t.primary
                                                                } else {
                                                                    t.surface_3
                                                                })
                                                                .border_1()
                                                                .border_color(if draft_role_hoist {
                                                                    t.primary
                                                                } else {
                                                                    t.border
                                                                })
                                                                .text_xs()
                                                                .text_color(if draft_role_hoist {
                                                                    t.ink_on_primary
                                                                } else {
                                                                    t.ink_secondary
                                                                })
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(|this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ServerSettings {
                                                                                draft_role_hoist,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *draft_role_hoist =
                                                                                !*draft_role_hoist;
                                                                        }
                                                                        cx.notify();
                                                                    }),
                                                                )
                                                                .child(if draft_role_hoist {
                                                                    "✓ Display separately (Hoist)"
                                                                } else {
                                                                    "Display separately (Hoist)"
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .px(px(9.0))
                                                                .py(px(4.0))
                                                                .bg(if draft_role_mentionable {
                                                                    t.primary
                                                                } else {
                                                                    t.surface_3
                                                                })
                                                                .border_1()
                                                                .border_color(
                                                                    if draft_role_mentionable {
                                                                        t.primary
                                                                    } else {
                                                                        t.border
                                                                    },
                                                                )
                                                                .text_xs()
                                                                .text_color(
                                                                    if draft_role_mentionable {
                                                                        t.ink_on_primary
                                                                    } else {
                                                                        t.ink_secondary
                                                                    },
                                                                )
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(|this, _, _, cx| {
                                                                        if let Some(
                                                                            WorkspaceModal::ServerSettings {
                                                                                draft_role_mentionable,
                                                                                ..
                                                                            },
                                                                        ) = &mut this.active_modal
                                                                        {
                                                                            *draft_role_mentionable =
                                                                                !*draft_role_mentionable;
                                                                        }
                                                                        cx.notify();
                                                                    }),
                                                                )
                                                                .child(if draft_role_mentionable {
                                                                    "✓ Mentionable"
                                                                } else {
                                                                    "Mentionable"
                                                                }),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("ROLE ICON (20)"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(5.0))
                                                .child({
                                                    let none_active = draft_icon
                                                        .as_deref()
                                                        .is_none_or(|s| s.is_empty());
                                                    div()
                                                        .px(px(7.0))
                                                        .py(px(3.0))
                                                        .bg(if none_active {
                                                            t.primary
                                                        } else {
                                                            t.surface_3
                                                        })
                                                        .border_1()
                                                        .border_color(if none_active {
                                                            t.primary
                                                        } else {
                                                            t.border
                                                        })
                                                        .text_xs()
                                                        .text_color(if none_active {
                                                            t.ink_on_primary
                                                        } else {
                                                            t.ink_secondary
                                                        })
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                if let Some(
                                                                    WorkspaceModal::ServerSettings {
                                                                        draft_icon,
                                                                        ..
                                                                    },
                                                                ) = &mut this.active_modal
                                                                {
                                                                    *draft_icon = None;
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child("None")
                                                })
                                                .children(ALL_ROLE_ICONS.iter().map(|slug| {
                                                    let active =
                                                        draft_icon.as_deref() == Some(*slug);
                                                    let s = (*slug).to_string();
                                                    let icon_fg: Rgba = if active {
                                                        t.ink_on_primary.into()
                                                    } else {
                                                        t.ink.into()
                                                    };
                                                    div()
                                                        .px(px(7.0))
                                                        .py(px(3.0))
                                                        .bg(if active {
                                                            t.primary
                                                        } else {
                                                            t.surface_3
                                                        })
                                                        .border_1()
                                                        .border_color(if active {
                                                            t.primary
                                                        } else {
                                                            t.border
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .text_xs()
                                                        .text_color(if active {
                                                            t.ink_on_primary
                                                        } else {
                                                            t.ink
                                                        })
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                if let Some(
                                                                    WorkspaceModal::ServerSettings {
                                                                        draft_icon,
                                                                        ..
                                                                    },
                                                                ) = &mut this.active_modal
                                                                {
                                                                    *draft_icon = Some(s.clone());
                                                                }
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            assets::role_icon_name(slug),
                                                            12.0,
                                                            icon_fg,
                                                        ))
                                                        .child(*slug)
                                                })),
                                        )
                                        .child(
                                            div()
                                                .pt(px(4.0))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(t.ink_muted)
                                                        .child("PERMISSIONS"),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .bg(t.surface_3)
                                                                .border_1()
                                                                .border_color(t.border_strong)
                                                                .text_xs()
                                                                .text_color(t.ink)
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            if let Some(
                                                                                WorkspaceModal::ServerSettings {
                                                                                    draft_permissions,
                                                                                    ..
                                                                                },
                                                                            ) = &mut this.active_modal
                                                                            {
                                                                                *draft_permissions =
                                                                                    all_bits;
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    ),
                                                                )
                                                                .child("Turn All On"),
                                                        )
                                                        .child(
                                                            div()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .bg(t.surface_3)
                                                                .border_1()
                                                                .border_color(t.border_strong)
                                                                .text_xs()
                                                                .text_color(t.ink_secondary)
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        |this, _, _, cx| {
                                                                            if let Some(
                                                                                WorkspaceModal::ServerSettings {
                                                                                    draft_permissions,
                                                                                    ..
                                                                                },
                                                                            ) = &mut this.active_modal
                                                                            {
                                                                                *draft_permissions =
                                                                                    0;
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    ),
                                                                )
                                                                .child("Turn All Off"),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.0))
                                                .children(PERMISSION_DEFS.iter().map(
                                                    |(bit, label, desc)| {
                                                        let enabled =
                                                            (draft_permissions & *bit) == *bit;
                                                        let b = *bit;
                                                        div()
                                                            .px(px(8.0))
                                                            .py(px(6.0))
                                                            .bg(t.surface_2)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .flex()
                                                            .items_center()
                                                            .justify_between()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .font_weight(
                                                                                gpui::FontWeight::MEDIUM,
                                                                            )
                                                                            .text_color(t.ink)
                                                                            .child(*label),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(t.ink_muted)
                                                                            .child(*desc),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .gap(px(4.0))
                                                                    .child(
                                                                        div()
                                                                            .px(px(7.0))
                                                                            .py(px(3.0))
                                                                            .bg(if enabled {
                                                                                t.primary
                                                                            } else {
                                                                                t.surface_3
                                                                            })
                                                                            .text_xs()
                                                                            .text_color(if enabled {
                                                                                t.ink_on_primary
                                                                            } else {
                                                                                t.ink_secondary
                                                                            })
                                                                            .cursor_pointer()
                                                                            .on_mouse_down(
                                                                                MouseButton::Left,
                                                                                cx.listener(
                                                                                    move |this, _, _, cx| {
                                                                                        if let Some(
                                                                                            WorkspaceModal::ServerSettings {
                                                                                                draft_permissions,
                                                                                                ..
                                                                                            },
                                                                                        ) = &mut this.active_modal
                                                                                        {
                                                                                            *draft_permissions |= b;
                                                                                        }
                                                                                        cx.notify();
                                                                                    },
                                                                                ),
                                                                            )
                                                                            .child("Turn On"),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .px(px(7.0))
                                                                            .py(px(3.0))
                                                                            .bg(if !enabled {
                                                                                t.primary
                                                                            } else {
                                                                                t.surface_3
                                                                            })
                                                                            .text_xs()
                                                                            .text_color(
                                                                                if !enabled {
                                                                                    t.ink_on_primary
                                                                                } else {
                                                                                    t.ink_secondary
                                                                                },
                                                                            )
                                                                            .cursor_pointer()
                                                                            .on_mouse_down(
                                                                                MouseButton::Left,
                                                                                cx.listener(
                                                                                    move |this, _, _, cx| {
                                                                                        if let Some(
                                                                                            WorkspaceModal::ServerSettings {
                                                                                                draft_permissions,
                                                                                                ..
                                                                                            },
                                                                                        ) = &mut this.active_modal
                                                                                        {
                                                                                            *draft_permissions &= !b;
                                                                                        }
                                                                                        cx.notify();
                                                                                    },
                                                                                ),
                                                                            )
                                                                            .child("Turn Off"),
                                                                    ),
                                                            )
                                                    },
                                                )),
                                        )
                                        .child(
                                            div().flex().child(
                                                div()
                                                    .px(px(14.0))
                                                    .py(px(7.0))
                                                    .bg(t.primary)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink_on_primary)
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.save_server_settings_role_full(cx);
                                                        }),
                                                    )
                                                    .child(if self.modal_busy {
                                                        "Saving..."
                                                    } else {
                                                        "Save Role"
                                                    }),
                                            ),
                                        )
                                    })
                                    .when(tab == ServerSettingsTab::Invites, |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(t.ink_muted)
                                                        .child(format!(
                                                            "ACTIVE INVITES ({})",
                                                            invites.len()
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .bg(t.primary)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.create_invite_in_settings(
                                                                    sid_inv_create.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child("+ Create Invite"),
                                                ),
                                        )
                                        .when(tab_loading, |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("Loading invites..."),
                                            )
                                        })
                                        .when(!tab_loading && invites.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("No active invites."),
                                            )
                                        })
                                        .children(invites.into_iter().map(|inv| {
                                            let copy_url = format!("{base_url}/invite/{}", inv.code);
                                            let del_sid = server_id.clone();
                                            let del_code = inv.code.clone();
                                            div()
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(t.ink)
                                                                .child(inv.code),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(format!(
                                                                    "Uses: {}{}",
                                                                    inv.uses,
                                                                    inv.max_uses
                                                                        .map(|m| format!("/{m}"))
                                                                        .unwrap_or_default()
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .bg(t.surface_3)
                                                                .text_xs()
                                                                .text_color(t.ink)
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            cx.write_to_clipboard(
                                                                                ClipboardItem::new_string(
                                                                                    copy_url.clone(),
                                                                                ),
                                                                            );
                                                                            this.status_banner = Some(
                                                                                "Invite link copied.".into(),
                                                                            );
                                                                            cx.notify();
                                                                        },
                                                                    ),
                                                                )
                                                                .child("Copy"),
                                                        )
                                                        .child(
                                                            div()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .bg(t.surface_3)
                                                                .text_xs()
                                                                .text_color(t.danger)
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.delete_invite_in_settings(
                                                                                del_sid.clone(),
                                                                                del_code.clone(),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ),
                                                                )
                                                                .child("Delete"),
                                                        ),
                                                )
                                        }))
                                    })
                                    .when(tab == ServerSettingsTab::Bans, |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child(format!("BANNED USERS ({})", bans.len())),
                                        )
                                        .when(tab_loading, |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("Loading bans..."),
                                            )
                                        })
                                        .when(!tab_loading && bans.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("No banned users."),
                                            )
                                        })
                                        .children(bans.into_iter().map(|b| {
                                            let u_sid = server_id.clone();
                                            let u_id = b.user.id.clone();
                                            div()
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(t.ink)
                                                                .child(format!(
                                                                    "{} (@{})",
                                                                    b.user.display_name,
                                                                    b.user.username
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(
                                                                    b.reason.unwrap_or_else(|| {
                                                                        "No reason given".into()
                                                                    }),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(9.0))
                                                        .py(px(4.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.border_strong)
                                                        .text_xs()
                                                        .text_color(t.ink)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.unban_in_settings(
                                                                    u_sid.clone(),
                                                                    u_id.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                        .child("Unban"),
                                                )
                                        }))
                                    })
                                    .when(
                                        matches!(
                                            tab,
                                            ServerSettingsTab::Emojis | ServerSettingsTab::Sounds
                                        ),
                                        |el| el.children(expressions),
                                    )
                                    .when(tab == ServerSettingsTab::AuditLog, |el| {
                                        let filtered_logs: Vec<AuditLogEntry> = audit_logs
                                            .into_iter()
                                            .filter(|entry| {
                                                menus::audit_action_matches_filter(
                                                    &entry.action,
                                                    &audit_filter,
                                                )
                                            })
                                            .collect();
                                        let sid_prev = server_id.clone();
                                        let sid_next = server_id.clone();
                                        let prev_offset = audit_offset.saturating_sub(30);
                                        let next_offset = audit_offset + 30;
                                        el.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(t.ink_muted)
                                                        .child(format!(
                                                            "AUDIT LOG ({})",
                                                            filtered_logs.len()
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(4.0))
                                                        .children(
                                                            [
                                                                ("all", "All"),
                                                                ("server", "Server"),
                                                                ("channels", "Channels"),
                                                                ("roles", "Roles"),
                                                                ("members", "Members"),
                                                                ("expressions", "Expressions"),
                                                            ]
                                                            .into_iter()
                                                            .map(|(fk, flabel)| {
                                                                let active = audit_filter == fk;
                                                                let f_str = fk.to_string();
                                                                div()
                                                                    .px(px(7.0))
                                                                    .py(px(3.0))
                                                                    .bg(if active {
                                                                        t.primary
                                                                    } else {
                                                                        t.surface_3
                                                                    })
                                                                    .border_1()
                                                                    .border_color(if active {
                                                                        t.primary
                                                                    } else {
                                                                        t.border
                                                                    })
                                                                    .text_xs()
                                                                    .text_color(if active {
                                                                        t.ink_on_primary
                                                                    } else {
                                                                        t.ink_secondary
                                                                    })
                                                                    .cursor_pointer()
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                if let Some(
                                                                                    WorkspaceModal::ServerSettings {
                                                                                        audit_filter,
                                                                                        ..
                                                                                    },
                                                                                ) = &mut this.active_modal
                                                                                {
                                                                                    *audit_filter =
                                                                                        f_str.clone();
                                                                                }
                                                                                cx.notify();
                                                                            },
                                                                        ),
                                                                    )
                                                                    .child(flabel)
                                                            }),
                                                        ),
                                                ),
                                        )
                                        .when(tab_loading, |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("Loading audit log..."),
                                            )
                                        })
                                        .when(!tab_loading && filtered_logs.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("No matching audit log entries."),
                                            )
                                        })
                                        .children(filtered_logs.into_iter().map(|entry| {
                                            let actor = entry
                                                .actor
                                                .map(|a| a.display_name)
                                                .unwrap_or_else(|| "System".into());
                                            let action_label =
                                                menus::audit_action_label(&entry.action);
                                            let change_lines =
                                                menus::format_audit_changes(&entry.changes);
                                            let ts = entry
                                                .created_at
                                                .get(0..16)
                                                .unwrap_or(&entry.created_at)
                                                .replace('T', " ");
                                            div()
                                                .px(px(10.0))
                                                .py(px(8.0))
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(
                                                                    gpui::FontWeight::SEMIBOLD,
                                                                )
                                                                .text_color(t.ink)
                                                                .child(format!(
                                                                    "{actor} · {action_label}"
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family("Adwaita Mono")
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(ts),
                                                        ),
                                                )
                                                .when(!change_lines.is_empty(), |card| {
                                                    card.child(
                                                        div()
                                                            .pl(px(8.0))
                                                            .border_l_2()
                                                            .border_color(t.border_strong)
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0))
                                                            .children(change_lines.into_iter().map(
                                                                |line| {
                                                                    div()
                                                                        .font_family("Adwaita Mono")
                                                                        .text_xs()
                                                                        .text_color(t.ink_secondary)
                                                                        .child(line)
                                                                },
                                                            )),
                                                    )
                                                })
                                                .when_some(entry.reason, |r, reason| {
                                                    r.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .child(format!("Reason: {reason}")),
                                                    )
                                                })
                                        }))
                                        .when(!tab_loading && (audit_offset > 0 || audit_has_more), |el| {
                                            el.child(
                                                div()
                                                    .pt(px(6.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .px(px(10.0))
                                                            .py(px(5.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .text_xs()
                                                            .text_color(if audit_offset > 0 {
                                                                t.ink
                                                            } else {
                                                                t.ink_muted
                                                            })
                                                            .when(audit_offset > 0, |btn| {
                                                                btn.cursor_pointer().on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.load_audit_logs_page(
                                                                                sid_prev.clone(),
                                                                                prev_offset,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ),
                                                                )
                                                            })
                                                            .child("← Previous"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(10.0))
                                                            .py(px(5.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .text_xs()
                                                            .text_color(if audit_has_more {
                                                                t.ink
                                                            } else {
                                                                t.ink_muted
                                                            })
                                                            .when(audit_has_more, |btn| {
                                                                btn.cursor_pointer().on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.load_audit_logs_page(
                                                                                sid_next.clone(),
                                                                                next_offset,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ),
                                                                )
                                                            })
                                                            .child("Next →"),
                                                    ),
                                            )
                                        })
                                    }),
                            ),
                    )
                    .when_some(saved_notice, |el, msg| {
                        el.child(div().text_xs().text_color(t.success).child(msg))
                    })
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .into_any_element()
            }
            WorkspaceModal::LinkDevice {
                sas,
                status_text,
                enrolment_code,
                enrolment_ready,
                enrolment_copied,
            } => {
                let sas_formatted = sas.as_ref().map(|code| {
                    if code.len() == 6 {
                        format!("{} {}", &code[..3], &code[3..])
                    } else {
                        code.clone()
                    }
                });
                let approver_waiting = self.pending_approver_handshake.is_some();
                div()
                    .w(px(460.0))
                    .max_h(gpui::relative(0.92))
                    .id("link-device-modal")
                    .overflow_y_scroll()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(assets::icon("key-round", 16.0, t.ink.into()))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink)
                                            .child("Link This Device"),
                                    ),
                            )
                            .child(
                                div()
                                    .p(px(4.0))
                                    .hover(|s| s.bg(t.surface_3))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child(assets::icon("x", 14.0, t.ink_muted.into())),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_secondary)
                            .child("Scan this QR code or copy the code below on Web / Android (Settings → Encryption → Add a device), OR paste a transfer / invite code below."),
                    )
                    .when_some(enrolment_code, |el, code| {
                        let copy_code = code.clone();
                        let qr_el = crate::ui::qr::render_qr_matrix(
                            &code,
                            3.5,
                            rgb(0x111111).into(),
                            rgb(0xffffff).into(),
                        );
                        el.child(
                            div()
                                .p(px(12.0))
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(t.border_strong)
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .p(px(6.0))
                                        .bg(rgb(0xffffff))
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .child(qr_el),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.border)
                                        .font_family("Adwaita Mono")
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .truncate()
                                        .child(Self::truncate_preview(&code, 54)),
                                )
                                .child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .hover(|s| s.bg(t.surface_4))
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    copy_code.clone(),
                                                ));
                                                if let Some(WorkspaceModal::LinkDevice {
                                                    enrolment_copied,
                                                    ..
                                                }) = &mut this.active_modal
                                                {
                                                    *enrolment_copied = true;
                                                }
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon(
                                            if enrolment_copied { "check" } else { "copy" },
                                            12.0,
                                            t.ink.into(),
                                        ))
                                        .child(if enrolment_copied {
                                            "Code Copied"
                                        } else {
                                            "Copy Code"
                                        }),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .child("Paste Transfer / Enrolment Code"),
                            )
                            .child(self.modal_primary_input.clone()),
                    )
                    .when(approver_waiting, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .child("2FA / Security Code to Approve"),
                                )
                                .child(self.modal_secondary_input.clone()),
                        )
                    })
                    .when_some(sas_formatted, |el, code| {
                        el.child(
                            div()
                                .p(px(14.0))
                                .bg(t.surface_0)
                                .border_1()
                                .border_color(t.border_strong)
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child("VERIFICATION CODE (SAS)"),
                                )
                                .child(
                                    div()
                                        .font_family("Adwaita Mono")
                                        .text_xl()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.ink)
                                        .child(code),
                                ),
                        )
                    })
                    .when_some(status_text, |el, msg| {
                        el.child(div().text_xs().text_color(t.ink_secondary).child(msg))
                    })
                    .when_some(self.modal_error.clone(), |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .bg(t.surface_3)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            if approver_waiting {
                                                this.approve_pending_device_transfer(cx);
                                            } else if enrolment_ready {
                                                this.finish_enrolment_link(cx);
                                            } else {
                                                this.submit_link_device(cx);
                                            }
                                        }),
                                    )
                                    .child(if self.modal_busy {
                                        "Waiting for approval..."
                                    } else if approver_waiting {
                                        "Approve Device"
                                    } else if enrolment_ready {
                                        "Codes match · Confirm and finish"
                                    } else {
                                        "Link Device"
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            WorkspaceModal::SafetyNumber {
                peer_name,
                peer_id: _,
                number,
                loading,
                error,
                copied,
            } => {
                let copy_num = number.clone();
                let groups: Vec<String> = number
                    .as_deref()
                    .map(|n| n.split_whitespace().map(str::to_string).collect())
                    .unwrap_or_default();
                div()
                    .w(px(420.0))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(assets::icon("shield-check", 16.0, t.success.into()))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink)
                                            .child(format!("Safety Number · {peer_name}")),
                                    ),
                            )
                            .child(
                                div()
                                    .p(px(4.0))
                                    
                                    .hover(|s| s.bg(t.surface_3))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child(assets::icon("x", 14.0, t.ink_muted.into())),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_secondary)
                            .child("Compare this 60-digit safety number with your contact out-of-band to verify end-to-end encryption."),
                    )
                    .when(loading, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Computing safety number..."),
                        )
                    })
                    .when(!groups.is_empty(), |el| {
                        let rows: Vec<String> = groups
                            .chunks(4)
                            .map(|c| c.join("   "))
                            .collect();
                        el.child(
                            div()
                                .p(px(14.0))
                                
                                .bg(t.surface_0)
                                .border_1()
                                .border_color(t.border_strong)
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(8.0))
                                .children(rows.into_iter().map(|line| {
                                    div()
                                        .font_family("Adwaita Mono")
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .child(line)
                                })),
                        )
                    })
                    .when_some(error, |el, err| {
                        el.child(div().text_xs().text_color(t.danger).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .when_some(copy_num, |row, num| {
                                row.child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(7.0))
                                        
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border)
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .text_color(t.ink)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    num.clone(),
                                                ));
                                                if let Some(WorkspaceModal::SafetyNumber {
                                                    copied,
                                                    ..
                                                }) = &mut this.active_modal
                                                {
                                                    *copied = true;
                                                }
                                                cx.notify();
                                            }),
                                        )
                                        .child(assets::icon(
                                            if copied { "check" } else { "copy" },
                                            12.0,
                                            t.ink.into(),
                                        ))
                                        .child(if copied { "Copied" } else { "Copy Number" }),
                                )
                            })
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.close_modal(cx)),
                                    )
                                    .child("Done"),
                            ),
                    )
                    .into_any_element()
            }
        };

        div()
            .absolute()
            .inset_0()
            .bg(backdrop)
            .flex()
            .items_center()
            .justify_center()
            .child(card)
    }

    fn render_profile_popover(
        &self,
        pop: ProfilePopoverState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let backdrop = hsla(0.0, 0.0, 0.0, 0.56);
        let user = pop.user;
        let uid_copy = user.id.clone();
        let uid_dm = user.id.clone();
        let effect_meta = profile_effect_meta(&pop.effect);
        let banner_bg = user
            .accent_color
            .map(rgb)
            .map(Into::into)
            .unwrap_or(t.surface_3);
        let border_tint = effect_meta
            .map(|(_, _, _, hex)| rgb(hex).into())
            .unwrap_or(t.border_strong);
        let member_roles: Vec<(String, Option<String>, Option<u32>)> = pop
            .server_id
            .as_deref()
            .and_then(|sid| self.server_details.get(sid))
            .and_then(|d| {
                let m = d.members.iter().find(|m| m.user.id == user.id)?;
                let mut rs: Vec<_> = d
                    .roles
                    .iter()
                    .filter(|r| m.role_ids.contains(&r.id))
                    .collect();
                rs.sort_by(|a, b| b.position.cmp(&a.position));
                Some(
                    rs.into_iter()
                        .map(|r| {
                            (
                                r.name.clone(),
                                r.icon.as_deref().and_then(normalize_role_icon_id),
                                (r.color != 0).then_some(r.color),
                            )
                        })
                        .collect(),
                )
            })
            .unwrap_or_default();
        let listening_info: Option<(String, Option<String>, String, Option<String>, Option<String>)> =
            if pop.is_self && self.config.orangplayer_presence {
                self.current_track.as_ref().map(|tr| {
                    let sub = (!tr.artist.trim().is_empty()).then(|| tr.artist.clone());
                    let open = menus::activity_open_url(
                        true,
                        tr.url.as_deref(),
                        &tr.title,
                        sub.as_deref(),
                    );
                    (
                        tr.title.clone(),
                        sub,
                        if tr.app_name.trim().is_empty() {
                            "OrangPlayer".into()
                        } else {
                            tr.app_name.clone()
                        },
                        tr.art_url.clone(),
                        open,
                    )
                })
            } else {
                user.activities.iter().find_map(|a| {
                    let k = a.kind.to_ascii_lowercase();
                    if k == "music" || k == "listening" {
                        let sub = a.details.clone().filter(|s| !s.trim().is_empty());
                        let badge = a
                            .source
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or("OrangPlayer")
                            .to_string();
                        let open = menus::activity_open_url(
                            true,
                            a.url.as_deref(),
                            &a.name,
                            sub.as_deref(),
                        );
                        Some((a.name.clone(), sub, badge, a.image_url.clone(), open))
                    } else {
                        None
                    }
                })
            };
        let playing_info: Option<(String, Option<String>, Option<String>, Option<String>)> =
            user.activities.iter().find_map(|a| {
                let k = a.kind.to_ascii_lowercase();
                if k == "game" || k == "playing" {
                    let open = menus::activity_open_url(
                        false,
                        a.url.as_deref(),
                        &a.name,
                        a.details.as_deref(),
                    );
                    Some((
                        a.name.clone(),
                        a.details.clone().filter(|s| !s.trim().is_empty()),
                        a.image_url.clone(),
                        open,
                    ))
                } else {
                    None
                }
            });

        div()
            .absolute()
            .inset_0()
            .bg(backdrop)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.profile_popover = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .relative()
                    .w(px(520.0)).max_w(gpui::relative(0.94)).max_h(gpui::relative(0.92))
                    
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(border_tint)
                    .id("profile-card").overflow_y_scroll()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .flex()
                    .flex_col()

                    // banner strip
                    .child({
                        let banner_img = self.cached_image(user.banner_url.as_deref());
                        div()
                            .relative()
                            .h(px(148.0)).flex_shrink_0()
                            .w_full()
                            .overflow_hidden()
                            .bg(banner_bg)
                            .when_some(banner_img, |el, b_img| {
                                el.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .child(
                                            img(b_img)
                                                .w_full()
                                                .h(px(148.0))
                                                .object_fit(gpui::ObjectFit::Cover),
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .relative()
                                    .size_full()
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .flex()
                                    .items_start()
                                    .justify_end()
                                    .child(
                                        div()
                                            .p(px(4.0))
                                            
                                            .bg(t.surface_0)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.profile_popover = None;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(assets::icon("x", 13.0, t.ink_muted.into())),
                                    ),
                            )
                    })
                    // card body
                    .child(
                        div()
                            .relative()
                            .px(px(16.0))
                            .pb(px(16.0))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .mt(px(-50.0))
                                    .mb(px(10.0))
                                    .flex()
                                    .items_end()
                                    .justify_between()
                                    .child(
                                        div()
                                            .relative()
                                            .p(px(5.0))
                                            .bg(t.surface_2)
                                            .child(
                                                self.render_avatar_img(
                                                    user.avatar_url.as_deref(),
                                                    &user.display_name,
                                                    90.0,
                                                    t,
                                                ),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom(px(6.0))
                                                    .right(px(6.0))
                                                    .size(px(16.0))
                                                    .bg(t.status_color(&user.status))
                                                    .border_2()
                                                    .border_color(t.surface_2),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    
                                    .bg(t.surface_1)
                                    .p(px(14.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_base()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(
                                                                user.name_color
                                                                    .map(rgb)
                                                                    .map(Into::into)
                                                                    .unwrap_or(t.ink),
                                                            )
                                                            .child(user.display_name.clone()),
                                                    )
                                                    .when_some(
                                                        user.community_tag.clone(),
                                                        |r, tag| {
                                                            r.child(self.render_community_tag_pill(
                                                                tag, t, cx,
                                                            ))
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(match &user.pronouns {
                                                        Some(p) if !p.trim().is_empty() => {
                                                            format!("@{} · {p}", user.username)
                                                        }
                                                        _ => format!("@{}", user.username),
                                                    }),
                                            ),
                                    )
                            .when(!user.badges.is_empty(), |el| {
                                el.child(
                                    div().flex().child(assets::badge_row(
                                        &user.badges,
                                        t.surface_2,
                                        t.border_strong,
                                    )),
                                )
                            })
                            .when_some(
                                user.bio.clone().filter(|b| !b.trim().is_empty()),
                                |el, bio| {
                                    el.child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(8.0))
                                            .bg(t.surface_2)
                                            .border_1()
                                            .border_color(t.border)
                                            .text_xs()
                                            .text_color(t.ink_secondary)
                                            .child(self.render_inline_markdown(&bio, t, cx)),
                                    )
                                },
                            )
                            .when_some(
                                listening_info,
                                |el, (title, artist, badge, art_url, open_url)| {
                                    let art_img = self.cached_image(art_url.as_deref());
                                    el.child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(9.0))
                                            .bg(t.surface_2)
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .size(px(46.0))
                                                            .flex_shrink_0()
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .overflow_hidden()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(if let Some(img_arc) = art_img {
                                                                img(img_arc)
                                                                    .size(px(46.0))
                                                                    .object_fit(
                                                                        gpui::ObjectFit::Cover,
                                                                    )
                                                                    .into_any_element()
                                                            } else {
                                                                assets::icon(
                                                                    "music",
                                                                    18.0,
                                                                    t.ink_secondary.into(),
                                                                )
                                                                .into_any_element()
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        gpui::FontWeight::BOLD,
                                                                    )
                                                                    .text_color(t.ink_muted)
                                                                    .child(format!(
                                                                        "LISTENING · {}",
                                                                        badge.to_uppercase()
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        gpui::FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(t.ink)
                                                                    .truncate()
                                                                    .child(title),
                                                            )
                                                            .when_some(artist, |col, art| {
                                                                col.child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(
                                                                            t.ink_secondary,
                                                                        )
                                                                        .truncate()
                                                                        .child(art),
                                                                )
                                                            }),
                                                    ),
                                            )
                                            .when_some(open_url, |card, url| {
                                                card.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .px(px(10.0))
                                                        .py(px(6.0))
                                                        .bg(t.primary)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                if let Err(e) =
                                                                    platform::open_external_url(
                                                                        &url,
                                                                    )
                                                                {
                                                                    this.status_banner = Some(e);
                                                                    cx.notify();
                                                                }
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "music",
                                                            12.0,
                                                            t.ink_on_primary.into(),
                                                        ))
                                                        .child("Listen Along"),
                                                )
                                            }),
                                    )
                                },
                            )
                            .when_some(
                                playing_info,
                                |el, (game_name, details, art_url, open_url)| {
                                    let art_img = self.cached_image(art_url.as_deref());
                                    el.child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(8.0))
                                            .bg(t.surface_2)
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .size(px(40.0))
                                                            .flex_shrink_0()
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .overflow_hidden()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(if let Some(img_arc) = art_img {
                                                                img(img_arc)
                                                                    .size(px(40.0))
                                                                    .object_fit(
                                                                        gpui::ObjectFit::Cover,
                                                                    )
                                                                    .into_any_element()
                                                            } else {
                                                                assets::icon(
                                                                    "gamepad-2",
                                                                    16.0,
                                                                    t.ink_secondary.into(),
                                                                )
                                                                .into_any_element()
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        gpui::FontWeight::BOLD,
                                                                    )
                                                                    .text_color(t.ink_muted)
                                                                    .child("PLAYING A GAME"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        gpui::FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(t.ink)
                                                                    .truncate()
                                                                    .child(game_name),
                                                            )
                                                            .when_some(details, |col, det| {
                                                                col.child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(
                                                                            t.ink_secondary,
                                                                        )
                                                                        .truncate()
                                                                        .child(det),
                                                                )
                                                            }),
                                                    ),
                                            )
                                            .when_some(open_url, |card, url| {
                                                card.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .px(px(10.0))
                                                        .py(px(6.0))
                                                        .bg(t.primary)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                if let Err(e) =
                                                                    platform::open_external_url(
                                                                        &url,
                                                                    )
                                                                {
                                                                    this.status_banner = Some(e);
                                                                    cx.notify();
                                                                }
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "gamepad-2",
                                                            12.0,
                                                            t.ink_on_primary.into(),
                                                        ))
                                                        .child("Play Along"),
                                                )
                                            }),
                                    )
                                },
                            )
                            .when(!member_roles.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.ink_muted)
                                                .child("ROLES"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(5.0))
                                                .children(member_roles.into_iter().map(
                                                    |(rname, icon_id, rcol)| {
                                                        let col: Rgba = rcol
                                                            .map(rgb)
                                                            .unwrap_or_else(|| {
                                                                t.ink_secondary.into()
                                                            });
                                                        div()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            
                                                            .bg(t.surface_2)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(4.0))
                                                            .text_xs()
                                                            .text_color(t.ink_secondary)
                                                            .when_some(icon_id, |p, slug| {
                                                                p.child(assets::icon(
                                                                    assets::role_icon_name(&slug),
                                                                    12.0,
                                                                    col,
                                                                ))
                                                            })
                                                            .child(rname)
                                                    },
                                                )),
                                        ),
                                )
                            })
                            // actions
                            .child(
                                div()
                                    .pt(px(4.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .when(pop.is_self, |row| {
                                        row.child(
                                            div()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                
                                                .bg(t.primary)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.profile_popover = None;
                                                        cx.emit(WorkspaceEvent::OpenSettings);
                                                    }),
                                                )
                                                .child("Edit Profile"),
                                        )
                                    })
                                    .when(!pop.is_self, |row| {
                                        row.child(
                                            div()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                
                                                .bg(t.primary)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.profile_popover = None;
                                                        this.open_dm_with_user(uid_dm.clone(), cx);
                                                    }),
                                                )
                                                .child("Message"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            
                                            .bg(t.surface_3)
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .text_xs()
                                            .text_color(t.ink_secondary)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(uid_copy.clone()),
                                                    );
                                                    this.status_banner =
                                                        Some("User ID copied.".into());
                                                    cx.notify();
                                                }),
                                            )
                                            .child("Copy User ID"),
                                    ),
                            ),
                            ),
                    )
                    .when_some(
                        assets::render_profile_effect_overlay(&pop.effect),
                        |el, overlay| el.child(overlay),
                    ),
            )
    }

    fn render_member_row(
        &self,
        server_id: &str,
        m: crate::api::ServerMember,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sid_owned = server_id.to_string();
        let label = m
            .nickname
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&m.user.display_name)
            .to_string();
        let is_owner = self.is_server_owner(server_id, &m.user.id);
        let role_icon = self.member_role_icon(server_id, &m.user.id);
        let name_color = if m.user.status == "offline" {
            t.ink_muted
        } else {
            self.member_display_color(server_id, &m.user)
                .map(rgb)
                .map(Into::into)
                .unwrap_or(t.ink)
        };
        let tag = m.user.community_tag.clone();
        let user_pop = m.user.clone();
        let user_ctx = m.user.clone();
        let sid_ctx = server_id.to_string();
        let listening = if m.user.id == self.user.user.id && self.config.orangplayer_presence {
            self.current_track.as_ref().map(|tr| {
                if tr.artist.trim().is_empty() {
                    format!("Listening to {}", Self::truncate_preview(&tr.title, 18))
                } else {
                    format!(
                        "{} — {}",
                        Self::truncate_preview(&tr.title, 12),
                        Self::truncate_preview(&tr.artist, 10)
                    )
                }
            })
        } else {
            m.user.activities.iter().find_map(|a| {
                let k = a.kind.to_ascii_lowercase();
                if k == "music" || k == "listening" {
                    Some(match &a.details {
                        Some(art) if !art.trim().is_empty() => format!(
                            "{} — {}",
                            Self::truncate_preview(&a.name, 12),
                            Self::truncate_preview(art, 10)
                        ),
                        _ => format!("Listening to {}", Self::truncate_preview(&a.name, 18)),
                    })
                } else {
                    None
                }
            })
        };
        let playing = if listening.is_none() {
            m.user.activities.iter().find_map(|a| {
                let k = a.kind.to_ascii_lowercase();
                if k == "game" || k == "playing" {
                    Some(format!("Playing {}", Self::truncate_preview(&a.name, 18)))
                } else {
                    None
                }
            })
        } else {
            None
        };

        div()
            .flex()
            .items_center()
            .gap(px(9.0))
            .py(px(5.0))
            .px(px(6.0))
            
            .hover(|s| s.bg(t.surface_2))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_profile_popover(user_pop.clone(), Some(sid_owned.clone()), cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    this.open_context_menu(
                        ev.position,
                        menus::ContextMenuTarget::User {
                            user: user_ctx.clone(),
                            server_id: Some(sid_ctx.clone()),
                        },
                        cx,
                    );
                }),
            )
            .child(
                div()
                    .relative()
                    .size(px(32.0))
                    .flex_shrink_0()
                    .child(self.render_avatar_img(
                        m.user.avatar_url.as_deref(),
                        &label,
                        32.0,
                        t,
                    ))
                    .child(
                        div()
                            .absolute()
                            .bottom(px(-1.0))
                            .right(px(-1.0))
                            .size(px(10.0))
                            .bg(t.status_color(&m.user.status))
                            .border_2()
                            .border_color(t.surface_1),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(name_color)
                                    .child(Self::truncate_preview(&label, 16)),
                            )
                            .when_some(role_icon, |row, (icon_id, col)| {
                                row.child(Self::render_role_icon_badge(&icon_id, col, t))
                            })
                            .when(is_owner, |row| {
                                row.child(assets::icon("crown", 12.0, rgb(0xfacc15)))
                            })
                            .when_some(tag, |row, ct| {
                                row.child(self.render_community_tag_pill(ct, t, cx))
                            }),
                    )
                    .when_some(listening, |col, line| {
                        col.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(assets::icon("music", 11.0, t.ink_muted.into()))
                                .child(div().text_xs().text_color(t.ink_muted).child(line)),
                        )
                    })
                    .when_some(playing, |col, line| {
                        col.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(assets::icon("gamepad-2", 11.0, t.ink_muted.into()))
                                .child(div().text_xs().text_color(t.ink_muted).child(line)),
                        )
                    }),
            )
    }

    fn render_member_list(&self, server_id: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let detail = self.server_details.get(server_id);
        let mut hoisted_roles: Vec<crate::api::Role> = detail
            .map(|d| d.roles.iter().filter(|r| r.hoist).cloned().collect())
            .unwrap_or_default();
        hoisted_roles.sort_by(|a, b| b.position.cmp(&a.position));

        let all_members: Vec<crate::api::ServerMember> = detail
            .map(|d| d.members.iter().take(150).cloned().collect())
            .unwrap_or_default();

        let mut sections: Vec<(String, Vec<crate::api::ServerMember>)> = Vec::new();
        let mut assigned = std::collections::HashSet::new();

        for role in &hoisted_roles {
            let group: Vec<_> = all_members
                .iter()
                .filter(|m| {
                    m.user.status != "offline"
                        && m.role_ids.contains(&role.id)
                        && !assigned.contains(&m.user.id)
                })
                .cloned()
                .collect();
            if !group.is_empty() {
                for m in &group {
                    assigned.insert(m.user.id.clone());
                }
                sections.push((format!("{} — {}", role.name.to_uppercase(), group.len()), group));
            }
        }

        let online: Vec<_> = all_members
            .iter()
            .filter(|m| m.user.status != "offline" && !assigned.contains(&m.user.id))
            .cloned()
            .collect();
        if !online.is_empty() {
            sections.push((format!("ONLINE — {}", online.len()), online));
        }

        let offline: Vec<_> = all_members
            .iter()
            .filter(|m| m.user.status == "offline")
            .cloned()
            .collect();
        if !offline.is_empty() {
            sections.push((format!("OFFLINE — {}", offline.len()), offline));
        }

        div()
            .id("member-list-scroll")
            .w(px(240.0))
            .h_full()
            .overflow_y_scroll()
            .bg(t.surface_1)
            .border_l_1()
            .border_color(t.border)
            .px(px(10.0))
            .py(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .children(sections.into_iter().map(|(heading, group)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .pb(px(3.0))
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink_muted)
                            .child(heading),
                    )
                    .children(
                        group
                            .into_iter()
                            .map(|m| self.render_member_row(server_id, m, t, cx)),
                    )
            }))
    }
}