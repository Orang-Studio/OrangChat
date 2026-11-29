use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    div, img, prelude::*, px, rgb, ClipboardItem, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Image, ImageFormat, KeyDownEvent, Keystroke, MouseButton, Window,
};
use serde_json::json;

use crate::api::{
    ApiClient, AuthSession, ConnectionItem, ConnectionProvider, E2eeDevice, SelfUser, Server,
    TotpSetup, TotpStatus, UpdateProfileInput,
};
use crate::config::AppConfig;
use crate::e2ee::{ApproverHandshake, CodeLinkOutcome, E2eeManager, E2eeStatus};
use crate::media::{self, MediaDevice};
use crate::platform;
use crate::platform::game_presence::{DetectedGame, GameRegistry};
use crate::plugins::{self, InstalledPlugin};
use crate::theme::{Theme, ThemeMode, BUILTIN_THEMES};
use crate::ui::assets;
use crate::ui::qr;
use crate::ui::text_input::{TextInput, TextInputEvent};

const ACCENT_PRESETS: &[u32] = &[
    0xf5f5f5, 0xf43f5e, 0xec4899, 0xa855f7, 0x6366f1, 0x3b82f6, 0x06b6d4, 0x10b981, 0x84cc16,
    0xeab308, 0xf97316, 0x64748b,
];

const NAME_GRADIENTS: &[(u32, u32)] = &[
    (0x6366f1, 0x06b6d4),
    (0xec4899, 0xa855f7),
    (0x84cc16, 0x10b981),
    (0x3b82f6, 0x06b6d4),
    (0xa855f7, 0x3b82f6),
    (0xf43f5e, 0xeab308),
    (0xf5f5f5, 0x737373),
    (0xf97316, 0xf43f5e),
];

const PROFILE_EFFECTS: &[(&str, &str, &str, u32)] = &[
    ("none", "None", "Clean card without overlay", 0x737373),
    ("embers", "Ember Glow", "Warm breathing ember glow", 0xff6a1a),
    ("sakura", "Sakura", "Drifting cherry blossom petals", 0xf472b6),
    ("neon-rain", "Neon Rain", "Diagonal cyan & magenta streaks", 0x22d3ee),
    ("aurora", "Aurora", "Northern lights ribbon shimmer", 0x34d399),
    ("matrix", "Matrix Rain", "Cascading green console glyphs", 0x22c55e),
    ("starfield", "Starfield", "Twinkling stars & shooting streaks", 0x93c5fd),
    ("glitch", "Glitch", "Chromatic VHS scanline flicker", 0xe879f9),
];

const KEYBIND_DEFS: &[(&str, &str, &str)] = &[
    (
        "close_overlay",
        "Close Modal / Overlay",
        "Close settings, popups, or active overlays",
    ),
    (
        "quick_switcher",
        "Quick Switcher",
        "Jump to any server, channel, or DM",
    ),
    (
        "search",
        "Search Messages",
        "Search messages in the current channel or server",
    ),
    (
        "toggle_mute",
        "Toggle Mute",
        "Mute or unmute your microphone in voice calls",
    ),
    (
        "toggle_deafen",
        "Toggle Deafen",
        "Deafen or undeafen incoming voice audio",
    ),
    (
        "toggle_members",
        "Toggle Member List",
        "Show or hide the channel member sidebar",
    ),
    (
        "open_settings",
        "Open Settings",
        "Open the user settings view",
    ),
];

const FONT_SCALE_OPTIONS: &[(f32, &str)] = &[
    (0.85, "85%"),
    (0.95, "95%"),
    (1.00, "100%"),
    (1.10, "110%"),
    (1.20, "120%"),
    (1.30, "130%"),
];

const VOLUME_PRESETS: &[(f32, &str)] = &[
    (0.0, "0%"),
    (0.25, "25%"),
    (0.50, "50%"),
    (0.75, "75%"),
    (1.00, "100%"),
    (1.25, "125%"),
    (1.50, "150%"),
];

#[derive(Debug, Clone)]
pub enum SettingsEvent {
    Close,
    ThemeChanged(ThemeMode),
    ServerUrlChanged(String),
    ConfigUpdated(AppConfig),
    ProfileUpdated(Box<SelfUser>),
    StatusChanged(String),
    Logout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Profile,
    Connections,
    Privacy,
    Activity,
    Devices,
    Accessibility,
    Themes,
    Security,
    Encryption,
    Appearance,
    VoiceVideo,
    Keybinds,
    Ecosystem,
    Plugins,
    Desktop,
    About,
}

pub struct SettingsView {
    focus_handle: FocusHandle,
    needs_initial_focus: bool,
    api: ApiClient,
    config: AppConfig,
    user: SelfUser,
    theme: Theme,
    tab: SettingsTab,
    display_name_input: Entity<TextInput>,
    pronouns_input: Entity<TextInput>,
    bio_input: Entity<TextInput>,
    typing_text_input: Entity<TextInput>,
    server_url_input: Entity<TextInput>,
    plugin_path_input: Entity<TextInput>,
    totp_code_input: Entity<TextInput>,
    totp_password_input: Entity<TextInput>,
    totp_status: Option<TotpStatus>,
    totp_setup: Option<TotpSetup>,
    totp_backup_codes: Vec<String>,
    totp_busy: bool,
    sessions: Vec<AuthSession>,
    sessions_loading: bool,
    revoking_session_id: Option<String>,
    qr_login_code_input: Entity<TextInput>,
    qr_login_busy: bool,
    e2ee: Option<Arc<E2eeManager>>,
    e2ee_devices: Vec<E2eeDevice>,
    e2ee_devices_loading: bool,
    e2ee_devices_loaded: bool,
    e2ee_busy: bool,
    e2ee_linking: bool,
    e2ee_transfer_code_input: Entity<TextInput>,
    e2ee_security_code_input: Entity<TextInput>,
    e2ee_approver_code: Option<String>,
    e2ee_approver_handshake: Option<ApproverHandshake>,
    e2ee_email_login_token: Option<String>,
    e2ee_email_code_busy: bool,
    e2ee_enrolment_qr: Option<String>,
    e2ee_enrolment_sas: Option<String>,
    e2ee_enrolment_busy: bool,
    e2ee_revoking_device_id: Option<String>,
    audio_inputs: Vec<MediaDevice>,
    audio_outputs: Vec<MediaDevice>,
    cameras: Vec<MediaDevice>,
    media_devices_loaded: bool,
    media_devices_loading: bool,
    ptt_key_input: Entity<TextInput>,
    connections: Vec<ConnectionItem>,
    connection_providers: Vec<ConnectionProvider>,
    connections_loading: bool,
    connections_loaded: bool,
    connections_busy: bool,
    custom_conn_name_input: Entity<TextInput>,
    custom_conn_url_input: Entity<TextInput>,
    recording_keybind: Option<String>,
    accent_color: Option<u32>,
    name_color: Option<u32>,
    name_color_end: Option<u32>,
    profile_css: String,
    profile_effect: String,
    avatar_img: Option<Arc<Image>>,
    banner_img: Option<Arc<Image>>,
    servers: Vec<Server>,
    plugins: Vec<InstalledPlugin>,
    browsing_plugin: bool,
    detected_game: Option<DetectedGame>,
    update_status: Option<String>,
    checking_updates: bool,
    busy: bool,
    status_msg: Option<String>,
    error_msg: Option<String>,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn clamp_typing_text(raw: &str) -> String {
    raw.trim().chars().take(20).collect()
}

fn extract_qr_login_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        if let Some((_, tok)) = parsed.query_pairs().find(|(k, _)| k == "token") {
            let t = tok.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    if let Some(idx) = trimmed.find("token=") {
        let rest = &trimmed[idx + "token=".len()..];
        let tok = rest.split('&').next().unwrap_or(rest).trim();
        if !tok.is_empty() {
            return tok.to_string();
        }
    }
    trimmed.to_string()
}

fn format_keystroke(ks: &Keystroke) -> Option<String> {
    let key = ks.key.trim().to_ascii_lowercase();
    if key.is_empty()
        || matches!(
            key.as_str(),
            "control" | "shift" | "alt" | "platform" | "meta" | "super" | "command" | "function"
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

fn extract_profile_effect(css: &str) -> String {
    let lower = css.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(start) = rest.find("/*") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("*/") else {
            break;
        };
        let inner = after[..end].trim();
        if let Some(val) = inner.strip_prefix("oc-effect") {
            let trimmed = val.trim_start();
            if let Some(id_raw) = trimmed.strip_prefix(':') {
                let id = id_raw.trim();
                if PROFILE_EFFECTS.iter().any(|(k, _, _, _)| *k == id) {
                    return id.to_string();
                }
            }
        }
        rest = &after[end + 2..];
    }
    "none".to_string()
}

fn strip_profile_effect_from_css(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut i = 0;
    let bytes = css.as_bytes();
    while i < bytes.len() {
        if bytes[i..].starts_with(b"/*") {
            if let Some(rel_end) = css[i + 2..].find("*/") {
                let comment_end = i + 2 + rel_end + 2;
                let inner = css[i + 2..i + 2 + rel_end].trim().to_ascii_lowercase();
                let is_marker = inner
                    .strip_prefix("oc-effect")
                    .is_some_and(|rest| rest.trim_start().starts_with(':'));
                if is_marker {
                    i = comment_end;
                    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i] == b'\r' {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i] == b'\n' {
                        i += 1;
                    }
                    continue;
                }
            }
        }
        let ch = css[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn set_profile_effect_in_css(css: &str, effect_id: &str) -> String {
    let cleaned = strip_profile_effect_from_css(css);
    let norm = effect_id.trim().to_ascii_lowercase();
    if norm == "none" || !PROFILE_EFFECTS.iter().any(|(k, _, _, _)| *k == norm) {
        return cleaned;
    }
    let marker = format!("/* oc-effect:{norm} */");
    if cleaned.trim().is_empty() {
        marker
    } else {
        format!("{marker}\n{cleaned}")
    }
}

fn open_external_url(url: &str) {
    let url = url.to_string();
    std::thread::spawn(move || {
        if let Err(error) = platform::open_external_url(&url) {
            tracing::warn!(%error, "failed to open URL");
        }
    });
}

async fn patch_me_json(api: &ApiClient, body: serde_json::Value) -> Result<SelfUser, String> {
    let url = format!("{}/api/auth/me", api.base_url());
    let client = reqwest::Client::builder()
        .user_agent(format!(
            "OrangChatDesktop/{} (GPUI; {})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        ))
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client
        .patch(&url)
        .header("X-Client-Platform", "desktop")
        .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
        .json(&body);
    if let Some(token) = api.access_token() {
        req = req.bearer_auth(token);
    }
    let res = req.send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        let status = res.status().as_u16();
        let text = res.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| {
                v.get("message")
                    .or_else(|| v.get("error"))
                    .and_then(|s| s.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("HTTP {status}"));
        return Err(msg);
    }
    res.json::<SelfUser>().await.map_err(|e| e.to_string())
}

async fn fetch_profile_css(api: &ApiClient) -> Option<String> {
    let url = format!("{}/api/auth/me", api.base_url());
    let client = reqwest::Client::new();
    let mut req = client
        .get(&url)
        .header("X-Client-Platform", "desktop")
        .header("X-Client-Version", env!("CARGO_PKG_VERSION"));
    if let Some(token) = api.access_token() {
        req = req.bearer_auth(token);
    }
    let res = req.send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let val: serde_json::Value = res.json().await.ok()?;
    val.get("profileCss")
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

async fn fetch_image(api: &ApiClient, raw_url: Option<&str>) -> Option<Arc<Image>> {
    let raw = raw_url?.trim();
    if raw.is_empty() {
        return None;
    }
    let base = url::Url::parse(&format!("{}/", api.base_url().trim_end_matches('/'))).ok()?;
    let full = base.join(raw).ok()?;
    let mut req = reqwest::Client::new().get(full.clone());
    if full.origin() == base.origin() {
        if let Some(tok) = api.access_token() {
            req = req.bearer_auth(tok);
        }
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let ct = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let trimmed = bytes.iter().skip_while(|b| b.is_ascii_whitespace()).copied().take(6).collect::<Vec<u8>>();
    if ct.contains("svg") || trimmed.starts_with(b"<") {
        return None;
    }
    let fmt = if ct.contains("png") || bytes.starts_with(b"\x89PNG") {
        ImageFormat::Png
    } else if ct.contains("webp") {
        ImageFormat::Webp
    } else if ct.contains("gif") {
        ImageFormat::Gif
    } else {
        ImageFormat::Jpeg
    };
    Some(Arc::new(Image::from_bytes(fmt, bytes.to_vec())))
}

impl SettingsView {
    pub fn new(
        api: ApiClient,
        mut config: AppConfig,
        user: SelfUser,
        _theme: Theme,
        detected_game: Option<DetectedGame>,
        cx: &mut Context<Self>,
    ) -> Self {
        config.autostart = platform::is_autostart_enabled();
        if matches!(config.theme_id.as_str(), "obsidian" | "dark") && config.theme == ThemeMode::Light {
            config.theme_id = "light".to_string();
        }
        let theme = Theme::by_id(&config.theme_id);
        let display_name_input = cx.new(|cx| {
            let mut i = TextInput::new("Display Name", false, theme, cx);
            i.set_value(user.user.display_name.clone(), cx);
            i
        });
        let pronouns_input = cx.new(|cx| {
            let mut i = TextInput::new("they/them", false, theme, cx);
            if let Some(p) = &user.user.pronouns {
                i.set_value(p.clone(), cx);
            }
            i
        });
        let bio_input = cx.new(|cx| {
            let mut i = TextInput::new("Tell people about yourself", false, theme, cx);
            if let Some(b) = &user.user.bio {
                i.set_value(b.clone(), cx);
            }
            i
        });
        let typing_text_input = cx.new(|cx| {
            let mut i = TextInput::new("is typing", false, theme, cx);
            if let Some(tt) = &user.typing_text {
                i.set_value(tt.clone(), cx);
            }
            i
        });
        let server_url_input = cx.new(|cx| {
            let mut i = TextInput::new("https://chat.oranges.lt", false, theme, cx);
            i.set_value(config.server_url.clone(), cx);
            i
        });
        let plugin_path_input = cx.new(|cx| {
            TextInput::new(
                "Path to local plugin (.js, .mjs, .css, .json, .zip, .ocplugin)",
                false,
                theme,
                cx,
            )
        });
        let totp_code_input = cx.new(|cx| TextInput::new("6-digit authenticator or backup code", false, theme, cx));
        let totp_password_input = cx.new(|cx| TextInput::new("Account password (if set)", true, theme, cx));
        let qr_login_code_input = cx.new(|cx| {
            TextInput::new("Paste orangchat://login?token=... or login token", false, theme, cx)
        });
        let e2ee_transfer_code_input = cx.new(|cx| {
            TextInput::new("Paste orangchat:// transfer, enrolment, or invite code", false, theme, cx)
        });
        let e2ee_security_code_input = cx.new(|cx| {
            TextInput::new("Security verification code (TOTP or email code)", false, theme, cx)
        });
        let ptt_key_input = cx.new(|cx| {
            let mut i = TextInput::new("v", false, theme, cx);
            i.set_value(config.push_to_talk_key.clone(), cx);
            i
        });
        let custom_conn_name_input = cx.new(|cx| {
            TextInput::new("Link label (e.g. Website, GitHub)", false, theme, cx)
        });
        let custom_conn_url_input = cx.new(|cx| {
            TextInput::new("https://example.com", false, theme, cx)
        });
        cx.subscribe(&typing_text_input, |view, input, ev: &TextInputEvent, cx| match ev {
            TextInputEvent::Changed(val) => {
                if val.chars().count() > 20 {
                    let clamped: String = val.chars().take(20).collect();
                    input.update(cx, |i, cx| i.set_value(clamped, cx));
                }
            }
            TextInputEvent::Submit(_) => {
                if view.tab == SettingsTab::Privacy {
                    view.save_typing_text(cx);
                } else if view.tab == SettingsTab::Profile {
                    view.save_profile(cx);
                }
            }
            TextInputEvent::Escape => {}
        })
        .detach();
        cx.subscribe(&plugin_path_input, |view, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                view.install_plugin(cx);
            }
        })
        .detach();
        cx.subscribe(&e2ee_transfer_code_input, |view, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                view.accept_e2ee_code(cx);
            }
        })
        .detach();
        cx.subscribe(&e2ee_security_code_input, |view, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                view.finish_e2ee_approver_transfer(cx);
            }
        })
        .detach();
        cx.subscribe(&qr_login_code_input, |view, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                view.approve_qr_login(cx);
            }
        })
        .detach();
        cx.subscribe(&ptt_key_input, |view, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                view.save_ptt_key(cx);
            }
        })
        .detach();
        cx.subscribe(&custom_conn_url_input, |view, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Submit(_)) {
                view.add_custom_connection(cx);
            }
        })
        .detach();
        let installed_plugins = plugins::list_plugins();
        let accent_color = user.user.accent_color;
        let name_color = user.user.name_color;
        let name_color_end = user.user.name_color_end;
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            needs_initial_focus: true,
            api,
            config,
            user,
            theme,
            tab: SettingsTab::Profile,
            display_name_input,
            pronouns_input,
            bio_input,
            typing_text_input,
            server_url_input,
            plugin_path_input,
            totp_code_input,
            totp_password_input,
            totp_status: None,
            totp_setup: None,
            totp_backup_codes: Vec::new(),
            totp_busy: false,
            sessions: Vec::new(),
            sessions_loading: false,
            revoking_session_id: None,
            qr_login_code_input,
            qr_login_busy: false,
            e2ee: None,
            e2ee_devices: Vec::new(),
            e2ee_devices_loading: false,
            e2ee_devices_loaded: false,
            e2ee_busy: false,
            e2ee_linking: false,
            e2ee_transfer_code_input,
            e2ee_security_code_input,
            e2ee_approver_code: None,
            e2ee_approver_handshake: None,
            e2ee_email_login_token: None,
            e2ee_email_code_busy: false,
            e2ee_enrolment_qr: None,
            e2ee_enrolment_sas: None,
            e2ee_enrolment_busy: false,
            e2ee_revoking_device_id: None,
            audio_inputs: Vec::new(),
            audio_outputs: Vec::new(),
            cameras: Vec::new(),
            media_devices_loaded: false,
            media_devices_loading: false,
            ptt_key_input,
            connections: Vec::new(),
            connection_providers: Vec::new(),
            connections_loading: false,
            connections_loaded: false,
            connections_busy: false,
            custom_conn_name_input,
            custom_conn_url_input,
            recording_keybind: None,
            accent_color,
            name_color,
            name_color_end,
            profile_css: String::new(),
            profile_effect: "none".to_string(),
            avatar_img: None,
            banner_img: None,
            servers: Vec::new(),
            plugins: installed_plugins,
            browsing_plugin: false,
            detected_game,
            update_status: None,
            checking_updates: false,
            busy: false,
            status_msg: None,
            error_msg: None,
        };
        view.load_profile_extras(cx);
        view.load_security_data(cx);
        view.check_updates(cx);
        view
    }

    fn load_profile_extras(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let av_url = self.user.user.avatar_url.clone();
        let bn_url = self.user.user.banner_url.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let css = fetch_profile_css(&api).await;
            let servers = api.list_servers().await.unwrap_or_default();
            let av_img = fetch_image(&api, av_url.as_deref()).await;
            let bn_img = fetch_image(&api, bn_url.as_deref()).await;
            let _ = tx.send((css, servers, av_img, bn_img)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((css, servers, av_img, bn_img)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(c) = css {
                        view.profile_effect = extract_profile_effect(&c);
                        view.profile_css = c;
                    }
                    view.servers = servers;
                    if av_img.is_some() {
                        view.avatar_img = av_img;
                    }
                    if bn_img.is_some() {
                        view.banner_img = bn_img;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    #[allow(dead_code)]
    pub fn set_e2ee(&mut self, e2ee: Arc<E2eeManager>) {
        self.e2ee = Some(e2ee);
        self.e2ee_devices_loaded = false;
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.config.theme = theme.mode;
        for input in [
            &self.display_name_input,
            &self.pronouns_input,
            &self.bio_input,
            &self.typing_text_input,
            &self.server_url_input,
            &self.plugin_path_input,
            &self.totp_code_input,
            &self.totp_password_input,
            &self.qr_login_code_input,
            &self.e2ee_transfer_code_input,
            &self.e2ee_security_code_input,
            &self.ptt_key_input,
            &self.custom_conn_name_input,
            &self.custom_conn_url_input,
        ] {
            input.update(cx, |i, cx| i.set_theme(theme, cx));
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let is_plain_escape = ks.key == "escape"
            && !ks.modifiers.control
            && !ks.modifiers.alt
            && !ks.modifiers.shift
            && !ks.modifiers.platform;

        if let Some(target) = self.recording_keybind.clone() {
            if is_plain_escape {
                self.recording_keybind = None;
                self.status_msg = Some("Keybind recording cancelled.".into());
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if let Some(combo) = format_keystroke(ks) {
                self.recording_keybind = None;
                if target == "__ptt__" {
                    self.config.push_to_talk_key = combo.clone();
                    self.ptt_key_input
                        .update(cx, |i, cx| i.set_value(combo.clone(), cx));
                    let _ = self.config.save();
                    cx.emit(SettingsEvent::ConfigUpdated(self.config.clone()));
                    self.status_msg = Some(format!("Push-to-Talk key set to '{combo}'."));
                } else {
                    self.config.keybinds.insert(target, combo.clone());
                    let _ = self.config.save();
                    cx.emit(SettingsEvent::ConfigUpdated(self.config.clone()));
                    self.status_msg = Some(format!("Keybind recorded: '{combo}'."));
                }
                self.error_msg = None;
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }

        if is_plain_escape {
            cx.stop_propagation();
            cx.emit(SettingsEvent::Close);
        }
    }

    fn load_e2ee_devices(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_devices_loading {
            return;
        }
        self.e2ee_devices_loading = true;
        self.e2ee_devices_loaded = true;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.list_devices(&api).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.e2ee_devices_loading = false;
                    match res {
                        Ok(list) => view.e2ee_devices = list,
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn bootstrap_e2ee(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_busy {
            return;
        }
        self.e2ee_busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let status = e2ee.bootstrap(&api).await;
            let devices = e2ee.list_devices(&api).await.ok();
            let _ = tx.send((status, devices)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((status, devices)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.e2ee_busy = false;
                    if let Some(list) = devices {
                        view.e2ee_devices = list;
                        view.e2ee_devices_loaded = true;
                    }
                    match status {
                        E2eeStatus::Ready { .. } => {
                            view.status_msg = Some("End-to-end encryption is active.".into());
                        }
                        E2eeStatus::NeedsDeviceLink { .. } => {
                            view.status_msg = Some("Link this device with a transfer code from an existing device.".into());
                        }
                        E2eeStatus::Error(err) => view.error_msg = Some(err),
                        E2eeStatus::Uninitialized => {}
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_e2ee_approver_transfer(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_busy {
            return;
        }
        self.e2ee_busy = true;
        self.error_msg = None;
        self.status_msg = None;
        self.e2ee_approver_handshake = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.start_device_transfer_as_approver(&api).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.e2ee_busy = false;
                    match res {
                        Ok(code) => {
                            view.e2ee_approver_code = Some(code);
                            view.status_msg = Some("Transfer code ready. Enter it on the new device to pair.".into());
                            view.await_e2ee_approver_handshake(cx);
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn await_e2ee_approver_handshake(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.await_approver_handshake(&api).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if view.e2ee_approver_code.is_none() {
                        return;
                    }
                    match res {
                        Ok(hs) => {
                            view.e2ee_approver_handshake = Some(hs);
                            view.status_msg = Some("New device connected. Verify the 6-digit code matches, then approve.".into());
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn request_e2ee_email_code(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_email_code_busy {
            return;
        }
        self.e2ee_email_code_busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.request_transfer_email_code(&api).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.e2ee_email_code_busy = false;
                    match res {
                        Ok(login_token) => {
                            view.e2ee_email_login_token = Some(login_token);
                            view.status_msg = Some(
                                "Verification code sent to your email. Enter the code below and click Approve."
                                    .into(),
                            );
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn finish_e2ee_approver_transfer(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        let Some(hs) = self.e2ee_approver_handshake.clone() else {
            return;
        };
        if self.e2ee_busy {
            return;
        }
        let code = self.e2ee_security_code_input.read(cx).value().trim().to_string();
        if code.is_empty() {
            self.error_msg = Some("Enter your TOTP or email verification code to approve this device.".into());
            cx.notify();
            return;
        }
        self.e2ee_busy = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let email_login_token = self.e2ee_email_login_token.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = if let Some(tok) = email_login_token.as_deref() {
                e2ee.finish_approver_transfer_with_email(&api, &hs, &code, tok)
                    .await
            } else {
                e2ee.finish_approver_transfer(&api, &hs, &code, None).await
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.e2ee_busy = false;
                    match res {
                        Ok(dev) => {
                            view.e2ee_approver_code = None;
                            view.e2ee_approver_handshake = None;
                            view.e2ee_email_login_token = None;
                            view.e2ee_security_code_input.update(cx, |i, cx| i.clear(cx));
                            view.status_msg = Some(format!("Approved and linked '{}'.", dev.name));
                            view.load_e2ee_devices(cx);
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn accept_e2ee_code(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_linking {
            return;
        }
        let code = self.e2ee_transfer_code_input.read(cx).value().trim().to_string();
        if code.is_empty() {
            self.error_msg = Some("Paste an orangchat:// transfer or enrolment code first.".into());
            cx.notify();
            return;
        }
        self.e2ee_linking = true;
        self.error_msg = None;
        self.status_msg = Some("Processing transfer code and establishing handshake...".into());
        cx.notify();
        enum LinkMsg {
            SasTick,
            Done(Result<CodeLinkOutcome, String>),
        }
        let api = self.api.clone();
        let (tx, rx) = async_channel::unbounded();
        let tx_poll = tx.clone();
        let e2ee_poll = e2ee.clone();
        crate::runtime::spawn(async move {
            let poll_handle = tokio::spawn(async move {
                let mut last: Option<String> = None;
                loop {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    let cur = e2ee_poll.active_transfer_sas();
                    if cur != last {
                        last = cur;
                        if tx_poll.send(LinkMsg::SasTick).await.is_err() {
                            break;
                        }
                    }
                }
            });
            let res = e2ee
                .parse_and_accept_code(&api, &code, "OrangChat Desktop")
                .await;
            poll_handle.abort();
            let _ = tx.send(LinkMsg::Done(res)).await;
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let mut done = false;
                let _ = this.update(cx, |view, cx| match msg {
                    LinkMsg::SasTick => {
                        if view
                            .e2ee
                            .as_ref()
                            .and_then(|m| m.active_transfer_sas())
                            .is_some()
                        {
                            view.status_msg = Some("Confirm the 6-digit verification code on your approving device.".into());
                        }
                        cx.notify();
                    }
                    LinkMsg::Done(res) => {
                        done = true;
                        view.e2ee_linking = false;
                        match res {
                            Ok(CodeLinkOutcome::Linked(_)) => {
                                view.e2ee_transfer_code_input.update(cx, |i, cx| i.clear(cx));
                                view.e2ee_enrolment_qr = None;
                                view.e2ee_enrolment_sas = None;
                                view.status_msg = Some("Device linked! End-to-end encryption is now active.".into());
                                view.load_e2ee_devices(cx);
                            }
                            Ok(CodeLinkOutcome::ApproverReady(hs)) => {
                                view.e2ee_transfer_code_input.update(cx, |i, cx| i.clear(cx));
                                view.e2ee_approver_handshake = Some(hs);
                                view.e2ee_email_login_token = None;
                                view.status_msg = Some(
                                    "New device connected! Verify the 6-digit SAS code matches, then approve below."
                                        .into(),
                                );
                            }
                            Err(e) => view.error_msg = Some(e),
                        }
                        cx.notify();
                    }
                });
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_e2ee_enrolment(&mut self, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_enrolment_busy {
            return;
        }
        self.e2ee_enrolment_busy = true;
        self.e2ee_enrolment_qr = None;
        self.e2ee_enrolment_sas = None;
        self.error_msg = None;
        self.status_msg = Some("Generating this device's enrolment QR & code...".into());
        cx.notify();

        enum EnrolMsg {
            QrReady(String),
            SasReady(String),
            Done(Result<E2eeStatus, String>),
        }

        let api = self.api.clone();
        let (tx, rx) = async_channel::unbounded();
        crate::runtime::spawn(async move {
            let session = match e2ee.begin_enrolment(&api, "OrangChat Desktop").await {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(EnrolMsg::Done(Err(e))).await;
                    return;
                }
            };
            let _ = tx.send(EnrolMsg::QrReady(session.qr.clone())).await;
            let adoption = match e2ee.await_enrolment_handshake(&api, session).await {
                Ok(a) => a,
                Err(e) => {
                    let _ = tx.send(EnrolMsg::Done(Err(e))).await;
                    return;
                }
            };
            let _ = tx.send(EnrolMsg::SasReady(adoption.sas.clone())).await;
            let finished = e2ee.finish_enrolment(&api, adoption).await;
            let _ = tx.send(EnrolMsg::Done(finished)).await;
        });

        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let mut done = false;
                let _ = this.update(cx, |view, cx| match msg {
                    EnrolMsg::QrReady(qr_uri) => {
                        view.e2ee_enrolment_qr = Some(qr_uri);
                        view.status_msg = Some(
                            "Scan this QR code or paste the code on an already-linked device to approve."
                                .into(),
                        );
                        cx.notify();
                    }
                    EnrolMsg::SasReady(sas) => {
                        view.e2ee_enrolment_sas = Some(sas);
                        view.status_msg = Some(
                            "Approver connected! Confirm the 6-digit verification code matches on your other device."
                                .into(),
                        );
                        cx.notify();
                    }
                    EnrolMsg::Done(res) => {
                        done = true;
                        view.e2ee_enrolment_busy = false;
                        match res {
                            Ok(_) => {
                                view.e2ee_enrolment_qr = None;
                                view.e2ee_enrolment_sas = None;
                                view.status_msg = Some(
                                    "Device linked! End-to-end encryption is now active.".into(),
                                );
                                view.load_e2ee_devices(cx);
                            }
                            Err(e) => {
                                if view.e2ee_enrolment_qr.is_some() {
                                    view.error_msg = Some(e);
                                }
                            }
                        }
                        cx.notify();
                    }
                });
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    fn save_typing_text(&mut self, cx: &mut Context<Self>) {
        let clamped = clamp_typing_text(self.typing_text_input.read(cx).value());
        self.typing_text_input
            .update(cx, |i, cx| i.set_value(clamped.clone(), cx));
        let msg = if clamped.is_empty() {
            "Typing indicator text reset to default."
        } else {
            "Custom typing indicator text saved."
        };
        self.patch_account_settings(
            UpdateProfileInput {
                typing_text: Some(clamped),
                ..Default::default()
            },
            msg,
            cx,
        );
    }

    fn approve_qr_login(&mut self, cx: &mut Context<Self>) {
        if self.qr_login_busy {
            return;
        }
        let raw = self.qr_login_code_input.read(cx).value().trim().to_string();
        let token = extract_qr_login_token(&raw);
        if token.is_empty() {
            self.error_msg = Some("Paste an orangchat://login?token=... code first.".into());
            cx.notify();
            return;
        }
        self.qr_login_busy = true;
        self.error_msg = None;
        self.status_msg = Some("Verifying sign-in QR code...".into());
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res: Result<(), String> = async {
                api.qr_scan(&token)
                    .await
                    .map_err(|e| format!("QR scan failed: {e}"))?;
                api.qr_approve(&token, None)
                    .await
                    .map_err(|e| format!("QR approve failed: {e}"))?;
                Ok(())
            }
            .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.qr_login_busy = false;
                    match res {
                        Ok(()) => {
                            view.qr_login_code_input.update(cx, |i, cx| i.clear(cx));
                            view.status_msg =
                                Some("Sign-in approved! The other device is now signed in.".into());
                            view.load_security_data(cx);
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn load_media_devices(&mut self, cx: &mut Context<Self>) {
        if self.media_devices_loading {
            return;
        }
        self.media_devices_loading = true;
        self.media_devices_loaded = true;
        cx.notify();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = tokio::task::spawn_blocking(|| {
                (
                    media::list_audio_inputs(),
                    media::list_audio_outputs(),
                    media::list_cameras(),
                )
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((inputs, outputs, cams)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.media_devices_loading = false;
                    view.audio_inputs = inputs;
                    view.audio_outputs = outputs;
                    view.cameras = cams;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save_ptt_key(&mut self, cx: &mut Context<Self>) {
        let next = self
            .ptt_key_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let final_key = if next.is_empty() {
            "v".to_string()
        } else {
            next
        };
        self.ptt_key_input
            .update(cx, |i, cx| i.set_value(final_key.clone(), cx));
        self.save_config_toggle(
            "Push-to-Talk key saved.",
            move |c| c.push_to_talk_key = final_key,
            cx,
        );
    }

    fn load_connections(&mut self, cx: &mut Context<Self>) {
        if self.connections_loading {
            return;
        }
        self.connections_loading = true;
        self.connections_loaded = true;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let items = api.list_connections().await;
            let providers = api.list_connection_providers().await;
            let _ = tx.send((items, providers)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((items, providers)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.connections_loading = false;
                    match items {
                        Ok(list) => view.connections = list,
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    if let Ok(provs) = providers {
                        view.connection_providers = provs;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn authorize_connection(&mut self, provider_key: String, provider_label: String, cx: &mut Context<Self>) {
        if self.connections_busy {
            return;
        }
        self.connections_busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.authorize_connection(&provider_key).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.connections_busy = false;
                    match res {
                        Ok(url) => match platform::open_external_url(&url) {
                            Ok(()) => {
                                view.status_msg = Some(format!(
                                    "Opened {provider_label} authorization in your browser. Click Refresh once linked."
                                ));
                            }
                            Err(err) => view.error_msg = Some(err),
                        },
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn add_custom_connection(&mut self, cx: &mut Context<Self>) {
        if self.connections_busy {
            return;
        }
        let name = self.custom_conn_name_input.read(cx).value().trim().to_string();
        let url = self.custom_conn_url_input.read(cx).value().trim().to_string();
        if name.is_empty() || url.is_empty() {
            self.error_msg = Some("Enter both a link label and a URL (https://...).".into());
            cx.notify();
            return;
        }
        self.connections_busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.add_custom_connection(&name, &url).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.connections_busy = false;
                    match res {
                        Ok(item) => {
                            view.connections.push(item);
                            view.custom_conn_name_input.update(cx, |i, cx| i.clear(cx));
                            view.custom_conn_url_input.update(cx, |i, cx| i.clear(cx));
                            view.status_msg = Some("Custom link added to your profile.".into());
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn toggle_connection_visibility(&mut self, id: String, visible: bool, cx: &mut Context<Self>) {
        if self.connections_busy {
            return;
        }
        self.connections_busy = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let cid = id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.update_connection_visibility(&cid, visible).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.connections_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(slot) = view.connections.iter_mut().find(|c| c.id == id) {
                                *slot = updated;
                            }
                            view.status_msg = Some(if visible {
                                "Connection is now visible on your profile.".into()
                            } else {
                                "Connection hidden from your profile.".into()
                            });
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn delete_connection(&mut self, id: String, cx: &mut Context<Self>) {
        if self.connections_busy {
            return;
        }
        self.connections_busy = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let cid = id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.delete_connection(&cid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.connections_busy = false;
                    match res {
                        Ok(()) => {
                            view.connections.retain(|c| c.id != id);
                            view.status_msg = Some("Connection disconnected.".into());
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn revoke_e2ee_device(&mut self, device_id: String, cx: &mut Context<Self>) {
        let Some(e2ee) = self.e2ee.clone() else {
            return;
        };
        if self.e2ee_revoking_device_id.is_some() {
            return;
        }
        self.e2ee_revoking_device_id = Some(device_id.clone());
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let did = device_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = e2ee.revoke_device(&api, &did).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.e2ee_revoking_device_id = None;
                    match res {
                        Ok(()) => {
                            view.status_msg = Some("Device revoked.".into());
                            view.load_e2ee_devices(cx);
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn load_security_data(&mut self, cx: &mut Context<Self>) {
        self.sessions_loading = true;
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let totp = api.get_totp_status().await.ok();
            let sessions = api.list_sessions().await;
            let _ = tx.send((totp, sessions)).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok((totp, sessions)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.sessions_loading = false;
                    if let Some(st) = totp {
                        view.user.two_factor_enabled = Some(st.enabled);
                        view.totp_status = Some(st);
                    }
                    if let Ok(list) = sessions {
                        view.sessions = list;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_totp_setup(&mut self, cx: &mut Context<Self>) {
        if self.totp_busy {
            return;
        }
        let pw = self.totp_password_input.read(cx).value().to_string();
        self.totp_busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .setup_totp(if pw.is_empty() { None } else { Some(pw.as_str()) })
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.totp_busy = false;
                    match res {
                        Ok(setup) => {
                            view.totp_setup = Some(setup);
                            view.status_msg = Some(
                                "Authenticator secret ready. Add it to Google Auth or Ente Auth, then enter the 6-digit code.".into(),
                            );
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn confirm_enable_totp(&mut self, cx: &mut Context<Self>) {
        if self.totp_busy {
            return;
        }
        let code = self.totp_code_input.read(cx).value().trim().to_string();
        if code.is_empty() {
            self.error_msg = Some("Enter the 6-digit code from your authenticator app.".into());
            cx.notify();
            return;
        }
        self.totp_busy = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.enable_totp(&code).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.totp_busy = false;
                    match res {
                        Ok(out) => {
                            let remaining = out.backup_codes.len() as u32;
                            view.totp_backup_codes = out.backup_codes;
                            view.totp_setup = None;
                            view.totp_status = Some(TotpStatus {
                                enabled: true,
                                backup_codes_remaining: remaining,
                            });
                            view.user.two_factor_enabled = Some(true);
                            view.totp_code_input.update(cx, |i, cx| i.clear(cx));
                            view.totp_password_input.update(cx, |i, cx| i.clear(cx));
                            view.status_msg = Some("Two-factor authentication enabled! Save your backup codes now.".into());
                            cx.emit(SettingsEvent::ProfileUpdated(Box::new(view.user.clone())));
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn confirm_disable_totp(&mut self, cx: &mut Context<Self>) {
        if self.totp_busy {
            return;
        }
        let code = self.totp_code_input.read(cx).value().trim().to_string();
        let pw = self.totp_password_input.read(cx).value().to_string();
        if code.is_empty() {
            self.error_msg = Some("Enter a current 6-digit TOTP or backup code to disable 2FA.".into());
            cx.notify();
            return;
        }
        self.totp_busy = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .disable_totp(if pw.is_empty() { None } else { Some(pw.as_str()) }, &code)
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.totp_busy = false;
                    match res {
                        Ok(()) => {
                            view.totp_status = Some(TotpStatus {
                                enabled: false,
                                backup_codes_remaining: 0,
                            });
                            view.totp_setup = None;
                            view.totp_backup_codes.clear();
                            view.user.two_factor_enabled = Some(false);
                            view.totp_code_input.update(cx, |i, cx| i.clear(cx));
                            view.totp_password_input.update(cx, |i, cx| i.clear(cx));
                            view.status_msg = Some("Two-factor authentication disabled.".into());
                            cx.emit(SettingsEvent::ProfileUpdated(Box::new(view.user.clone())));
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn regenerate_totp_backup_codes(&mut self, cx: &mut Context<Self>) {
        if self.totp_busy {
            return;
        }
        let code = self.totp_code_input.read(cx).value().trim().to_string();
        let pw = self.totp_password_input.read(cx).value().to_string();
        if code.is_empty() {
            self.error_msg = Some("Enter a current 6-digit authenticator code to regenerate backup codes.".into());
            cx.notify();
            return;
        }
        self.totp_busy = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .regenerate_backup_codes(if pw.is_empty() { None } else { Some(pw.as_str()) }, &code)
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.totp_busy = false;
                    match res {
                        Ok(codes) => {
                            let count = codes.len() as u32;
                            view.totp_backup_codes = codes;
                            if let Some(st) = &mut view.totp_status {
                                st.backup_codes_remaining = count;
                            }
                            view.totp_code_input.update(cx, |i, cx| i.clear(cx));
                            view.status_msg = Some(format!("Generated {count} new backup codes."));
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn revoke_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        if self.revoking_session_id.is_some() {
            return;
        }
        self.revoking_session_id = Some(session_id.clone());
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let sid = session_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.revoke_session(&sid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.revoking_session_id = None;
                    match res {
                        Ok(()) => {
                            view.sessions.retain(|s| s.id != session_id);
                            view.status_msg = Some("Session revoked.".into());
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn revoke_other_sessions(&mut self, cx: &mut Context<Self>) {
        if self.sessions_loading {
            return;
        }
        self.sessions_loading = true;
        self.error_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.revoke_other_sessions().await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.sessions_loading = false;
                    match res {
                        Ok(count) => {
                            view.sessions.retain(|s| s.current);
                            view.status_msg = Some(format!("Revoked {count} other session(s)."));
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn select_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        let next = Theme::by_id(id);
        self.config.theme_id = id.to_string();
        self.config.theme = next.mode;
        let _ = self.config.save();
        self.set_theme(next, cx);
        cx.emit(SettingsEvent::ConfigUpdated(self.config.clone()));
        if id == "obsidian" || id == "light" {
            cx.emit(SettingsEvent::ThemeChanged(next.mode));
        }
        let label = BUILTIN_THEMES
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, v)| *v)
            .unwrap_or(id);
        self.status_msg = Some(format!("Theme set to {label}."));
        self.error_msg = None;
        cx.notify();
    }

    fn save_config_toggle(
        &mut self,
        msg: &'static str,
        mutate: impl FnOnce(&mut AppConfig),
        cx: &mut Context<Self>,
    ) {
        mutate(&mut self.config);
        let _ = self.config.save();
        self.error_msg = None;
        self.status_msg = Some(msg.into());
        cx.emit(SettingsEvent::ConfigUpdated(self.config.clone()));
        cx.notify();
    }

    fn save_profile(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let display_name = self.display_name_input.read(cx).value().trim().to_string();
        let pronouns = self.pronouns_input.read(cx).value().trim().to_string();
        let bio = self.bio_input.read(cx).value().trim().to_string();
        let typing_text = clamp_typing_text(self.typing_text_input.read(cx).value());
        self.typing_text_input
            .update(cx, |i, cx| i.set_value(typing_text.clone(), cx));
        let next_css = set_profile_effect_in_css(&self.profile_css, &self.profile_effect);
        self.profile_css = next_css.clone();
        let mut body = serde_json::Map::new();
        if !display_name.is_empty() {
            body.insert("displayName".into(), json!(display_name));
        }
        body.insert(
            "pronouns".into(),
            if pronouns.is_empty() {
                serde_json::Value::Null
            } else {
                json!(pronouns)
            },
        );
        body.insert(
            "bio".into(),
            if bio.is_empty() {
                serde_json::Value::Null
            } else {
                json!(bio)
            },
        );
        body.insert("typingText".into(), json!(typing_text));
        body.insert("accentColor".into(), json!(self.accent_color));
        body.insert("nameColor".into(), json!(self.name_color));
        body.insert("nameColorEnd".into(), json!(self.name_color_end));
        body.insert(
            "profileCss".into(),
            if next_css.is_empty() {
                serde_json::Value::Null
            } else {
                json!(next_css)
            },
        );
        self.patch_profile_raw(serde_json::Value::Object(body), "Profile saved.", cx);
    }

    fn equip_community_tag(&mut self, server_id: Option<String>, cx: &mut Context<Self>) {
        let msg = if server_id.is_some() {
            "Community Tag equipped."
        } else {
            "Community Tag cleared."
        };
        self.patch_profile_raw(json!({ "communityTagServerId": server_id }), msg, cx);
    }

    fn patch_profile_raw(
        &mut self,
        body: serde_json::Value,
        success_msg: &'static str,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = patch_me_json(&api, body).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(updated) => {
                            view.accent_color = updated.user.accent_color;
                            view.name_color = updated.user.name_color;
                            view.name_color_end = updated.user.name_color_end;
                            view.user = updated.clone();
                            view.status_msg = Some(success_msg.into());
                            cx.emit(SettingsEvent::ProfileUpdated(Box::new(updated)));
                        }
                        Err(e) => view.error_msg = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn refresh_account(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.get_me().await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(updated) => {
                            view.user = updated.clone();
                            view.status_msg = Some("Account security status refreshed.".into());
                            cx.emit(SettingsEvent::ProfileUpdated(Box::new(updated)));
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn patch_account_settings(
        &mut self,
        payload: UpdateProfileInput,
        success_msg: &'static str,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error_msg = None;
        self.status_msg = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.update_profile(&payload).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(updated) => {
                            view.user = updated.clone();
                            view.status_msg = Some(success_msg.into());
                            cx.emit(SettingsEvent::ProfileUpdated(Box::new(updated)));
                        }
                        Err(e) => view.error_msg = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save_server_url(&mut self, cx: &mut Context<Self>) {
        let next = self
            .server_url_input
            .read(cx)
            .value()
            .trim()
            .trim_end_matches('/')
            .to_string();
        if next.starts_with("http://") || next.starts_with("https://") {
            self.config.server_url = next.clone();
            let _ = self.config.save();
            self.status_msg = Some("Server URL saved (takes effect on next sign-in).".into());
            self.error_msg = None;
            cx.emit(SettingsEvent::ServerUrlChanged(next));
        } else {
            self.error_msg = Some("URL must start with http:// or https://".into());
        }
        cx.notify();
    }

    fn toggle_autostart(&mut self, cx: &mut Context<Self>) {
        let next = !self.config.autostart;
        match platform::set_autostart(next) {
            Ok(()) => {
                self.config.autostart = next;
                let _ = self.config.save();
                self.error_msg = None;
                self.status_msg = Some(if next {
                    "Autostart on login enabled.".into()
                } else {
                    "Autostart on login disabled.".into()
                });
                cx.emit(SettingsEvent::ConfigUpdated(self.config.clone()));
            }
            Err(err) => self.error_msg = Some(err),
        }
        cx.notify();
    }

    fn toggle_notifications(&mut self, cx: &mut Context<Self>) {
        let next = !self.config.notifications_enabled;
        self.save_config_toggle(
            if next {
                "Desktop notifications enabled."
            } else {
                "Desktop notifications muted."
            },
            move |c| c.notifications_enabled = next,
            cx,
        );
    }

    fn toggle_game_presence(&mut self, cx: &mut Context<Self>) {
        let next = !self.config.game_presence_enabled;
        self.config.game_presence_enabled = next;
        let _ = self.config.save();
        cx.emit(SettingsEvent::ConfigUpdated(self.config.clone()));
        self.patch_account_settings(
            UpdateProfileInput {
                game_activity: Some(next),
                ..Default::default()
            },
            if next {
                "Game presence detection enabled."
            } else {
                "Game presence detection disabled."
            },
            cx,
        );
    }

    fn rescan_game(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let found = tokio::task::spawn_blocking(|| GameRegistry::load_embedded().detect_running())
                .await
                .ok()
                .flatten();
            let _ = tx.send(found).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(found) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.detected_game = found;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
        self.update_status = Some("Checking for updates...".into());
        cx.notify();
        let server_url = self.config.server_url.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = platform::check_for_updates(&server_url).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.checking_updates = false;
                    match res {
                        Ok(info) => view.update_status = Some(info.message),
                        Err(err) => {
                            view.update_status = Some(format!(
                                "v{} (update check unavailable: {err})",
                                env!("CARGO_PKG_VERSION")
                            ));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn browse_plugin_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browsing_plugin {
            return;
        }
        self.browsing_plugin = true;
        self.error_msg = None;
        self.status_msg = None;
        let input_focus = self.plugin_path_input.focus_handle(cx);
        cx.notify();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = tokio::task::spawn_blocking(plugins::pick_plugin_file)
                .await
                .unwrap_or_else(|e| Err(format!("File picker task failed: {e}")));
            let _ = tx.send(res).await;
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update_in(cx, |view, window, cx| {
                    view.browsing_plugin = false;
                    match res {
                        Ok(Some(path)) => {
                            let display = path.to_string_lossy().to_string();
                            view.plugin_path_input
                                .update(cx, |input, cx| input.set_value(display, cx));
                        }
                        Ok(None) => {}
                        Err(err) => {
                            view.error_msg = Some(err);
                            window.focus(&input_focus, cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn install_plugin(&mut self, cx: &mut Context<Self>) {
        let raw = self.plugin_path_input.read(cx).value().trim().to_string();
        let trimmed = raw.trim_matches('"').trim_matches('\'').trim();
        if trimmed.is_empty() {
            self.error_msg = Some("Please enter or browse for a local plugin file path.".into());
            self.status_msg = None;
            cx.notify();
            return;
        }
        let path = PathBuf::from(trimmed);
        match plugins::install_local_plugin(&path) {
            Ok(installed) => {
                self.plugins = plugins::list_plugins();
                self.plugin_path_input.update(cx, |i, cx| i.clear(cx));
                self.error_msg = None;
                self.status_msg = Some(format!(
                    "Installed '{}' ({}, {}).",
                    installed.filename,
                    installed.kind.to_uppercase(),
                    plugins::format_bytes(installed.size_bytes)
                ));
            }
            Err(err) => {
                self.status_msg = None;
                self.error_msg = Some(err);
            }
        }
        cx.notify();
    }

    fn toggle_plugin(&mut self, id: &str, cx: &mut Context<Self>) {
        match plugins::toggle_plugin(id) {
            Ok(updated) => {
                self.plugins = plugins::list_plugins();
                self.error_msg = None;
                self.status_msg = Some(format!(
                    "{} plugin '{}'.",
                    if updated.enabled { "Enabled" } else { "Disabled" },
                    updated.name
                ));
            }
            Err(err) => {
                self.status_msg = None;
                self.error_msg = Some(err);
            }
        }
        cx.notify();
    }

    fn remove_plugin(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        match plugins::remove_plugin(id) {
            Ok(()) => {
                self.plugins = plugins::list_plugins();
                self.error_msg = None;
                self.status_msg = Some(format!("Removed plugin '{name}'."));
            }
            Err(err) => {
                self.status_msg = None;
                self.error_msg = Some(err);
            }
        }
        cx.notify();
    }

    fn section_heading(title: &'static str, t: Theme) -> impl IntoElement {
        div()
            .text_xs()
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(t.ink_muted)
            .child(title)
    }

    fn toggle_row(
        title: &'static str,
        subtitle: impl Into<gpui::SharedString>,
        enabled: bool,
        t: Theme,
        on_toggle: impl Fn(&mut Self, &gpui::MouseDownEvent, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .bg(t.surface_2)
            .border_1()
            .border_color(t.border)
            .p(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .min_w(px(0.0))
                    .flex_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.ink)
                            .child(title),
                    )
                    .child(div().text_xs().text_color(t.ink_muted).child(subtitle.into())),
            )
            .child(
                div()
                    .px(px(12.0))
                    .py(px(5.0))
                    .border_1()
                    .border_color(if enabled { t.primary } else { t.border_strong })
                    .bg(if enabled { t.primary } else { t.surface_3 })
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if enabled {
                        t.ink_on_primary
                    } else {
                        t.ink_secondary
                    })
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(on_toggle))
                    .child(if enabled { "On" } else { "Off" }),
            )
    }

    fn ecosystem_card(
        icon_name: &'static str,
        title: &'static str,
        badge: &'static str,
        subtitle: &'static str,
        enabled: Option<bool>,
        link_label: Option<&'static str>,
        link_url: Option<&'static str>,
        t: Theme,
        on_toggle: Option<
            Box<dyn Fn(&mut Self, &gpui::MouseDownEvent, &mut Window, &mut Context<Self>)>,
        >,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut actions = div().flex().items_center().gap(px(8.0));
        if let (Some(label), Some(url)) = (link_label, link_url) {
            actions = actions.child(
                div()
                    .px(px(10.0))
                    .py(px(5.0))
                    .bg(t.surface_3)
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_xs()
                    .text_color(t.ink)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            open_external_url(url);
                            this.status_msg = Some(format!("Opened {url}"));
                            cx.notify();
                        }),
                    )
                    .child(assets::icon("external-link", 12.0, t.ink_secondary.into()))
                    .child(label),
            );
        }
        if let (Some(is_on), Some(cb)) = (enabled, on_toggle) {
            actions = actions.child(
                div()
                    .px(px(12.0))
                    .py(px(5.0))
                    .border_1()
                    .border_color(if is_on { t.primary } else { t.border_strong })
                    .bg(if is_on { t.primary } else { t.surface_3 })
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if is_on {
                        t.ink_on_primary
                    } else {
                        t.ink_secondary
                    })
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev, w, cx| cb(this, ev, w, cx)))
                    .child(if is_on { "On" } else { "Off" }),
            );
        }
        div()
            .bg(t.surface_2)
            .border_1()
            .border_color(t.border)
            .p(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .min_w(px(0.0))
                    .flex_1()
                    .child(
                        div()
                            .w(px(34.0))
                            .h(px(34.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(assets::icon(icon_name, 16.0, t.ink.into())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .min_w(px(0.0))
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .bg(t.surface_3)
                                            .border_1()
                                            .border_color(t.border)
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child(badge),
                                    ),
                            )
                            .child(div().text_xs().text_color(t.ink_secondary).child(subtitle)),
                    ),
            )
            .child(actions)
    }

    fn render_profile_tab(&self, t: Theme, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = self.accent_color;
        let name_c = self.name_color;
        let name_end = self.name_color_end;
        let active_effect = self.profile_effect.clone();
        let equipped_tag_server = self
            .user
            .community_tag_server_id
            .clone()
            .or_else(|| self.user.user.community_tag.as_ref().map(|c| c.server_id.clone()));
        let available_tags: Vec<&Server> = self
            .servers
            .iter()
            .filter(|s| s.community_tag.as_deref().is_some_and(|v| !v.is_empty()))
            .collect();
        let effect_marker_label = "Choose an animation for your profile card.";
        let name_preview_color = name_c.map(|c| rgb(c).into()).unwrap_or(t.ink);
        let name_preview_text = self.display_name_input.read(cx).value().trim().to_string();
        let preview_display = if name_preview_text.is_empty() {
            self.user.user.display_name.clone()
        } else {
            name_preview_text
        };
        let preview_pronouns = self.pronouns_input.read(cx).value().trim().to_string();
        let preview_bio = self.bio_input.read(cx).value().trim().to_string();
        let banner_bg = accent.map(rgb).map(Into::into).unwrap_or(t.surface_3);
        let effect_badge = PROFILE_EFFECTS
            .iter()
            .find(|(id, _, _, _)| *id == active_effect.as_str() && *id != "none")
            .map(|(id, label, _, hex)| {
                let icon_name = match *id {
                    "embers" => "flame",
                    "sakura" => "sparkles",
                    "neon-rain" => "zap",
                    "aurora" => "sun",
                    "matrix" => "terminal",
                    "starfield" => "star",
                    "glitch" => "cpu",
                    _ => "sparkles",
                };
                (*label, icon_name, *hex)
            });
        let initials = preview_display
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();

        let preview = div()
                    .relative()
                    .w(if wide { px(350.) } else { px(420.) }).max_w_full().flex_shrink_0()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .overflow_hidden()
                    .flex()
                    .flex_col()

                    .child(
                        div()
                            .relative()
                            .h(px(112.0))
                            .w_full()
                            .overflow_hidden()
                            .bg(banner_bg)
                            .when_some(self.banner_img.clone(), |el, b_img| {
                                el.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .child(
                                            img(b_img)
                                                .w_full()
                                                .h(px(112.0))
                                                .object_fit(gpui::ObjectFit::Cover),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .px(px(16.0))
                            .pb(px(16.0))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .mt(px(-46.0))
                                    .mb(px(10.0))
                                    .flex()
                                    .items_end()
                                    .justify_between()
                                    .child(
                                        div()
                                            .relative()
                                            .p(px(5.0))
                                            .rounded_full()
                                            .bg(t.surface_2)
                                            .child(
                                                div()
                                                    .size(px(78.0))
                                                    .rounded_full()
                                                    .overflow_hidden()
                                                    .bg(t.surface_3)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_lg()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.ink)
                                                    .child(if let Some(av) = self.avatar_img.clone() {
                                                        img(av)
                                                            .size(px(78.0))
                                                            .rounded_full()
                                                            .object_fit(gpui::ObjectFit::Cover)
                                                            .into_any_element()
                                                    } else {
                                                        div().child(initials).into_any_element()
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom(px(6.0))
                                                    .right(px(6.0))
                                                    .size(px(16.0))
                                                    .rounded_full()
                                                    .bg(t.status_color(&self.user.user.status))
                                                    .border_2()
                                                    .border_color(t.surface_2),
                                            ),
                                    )
                                    .when_some(effect_badge, |el, (label, icon_name, hex)| {
                                        el.child(
                                            div()
                                                .px(px(7.0))
                                                .py(px(3.0))
                                                .bg(t.surface_1)
                                                .border_1()
                                                .border_color(rgb(hex))
                                                .flex()
                                                .items_center()
                                                .gap(px(5.0))
                                                .text_xs()
                                                .text_color(t.ink)
                                                .child(assets::icon(icon_name, 11.0, rgb(hex)))
                                                .child(label),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .bg(t.surface_1)
                                    .p(px(12.0))
                                    .flex()
                                    .flex_col()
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
                                                            .text_base()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(name_preview_color)
                                                            .child(preview_display),
                                                    )
                                                    .when_some(
                                                        self.user.user.community_tag.clone(),
                                                        |el, tag| {
                                                            let icon_name =
                                                                assets::community_tag_icon_name(
                                                                    &tag.icon,
                                                                );
                                                            el.child(
                                                                div()
                                                                    .px(px(6.0))
                                                                    .py(px(2.0))
                                                                    .border_1()
                                                                    .border_color(t.border_strong)
                                                                    .bg(t.surface_3)
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(4.0))
                                                                    .text_xs()
                                                                    .text_color(t.ink)
                                                                    .child(assets::icon(
                                                                        icon_name,
                                                                        11.0,
                                                                        t.ink.into(),
                                                                    ))
                                                                    .child(tag.tag),
                                                            )
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(if preview_pronouns.is_empty() {
                                                        format!(
                                                            "@{} · {}",
                                                            self.user.user.username,
                                                            self.user.email
                                                        )
                                                    } else {
                                                        format!(
                                                            "@{} · {} · {}",
                                                            self.user.user.username,
                                                            preview_pronouns,
                                                            self.user.email
                                                        )
                                                    }),
                                            ),
                                    )
                                    .when(!self.user.user.badges.is_empty(), |el| {
                                        el.child(
                                            div().flex().child(assets::badge_row(
                                                &self.user.user.badges,
                                                t.surface_2,
                                                t.border_strong,
                                            )),
                                        )
                                    })
                                    .when(!preview_bio.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .pt(px(4.0))
                                                .border_t_1()
                                                .border_color(t.border)
                                                .text_xs()
                                                .text_color(t.ink_secondary)
                                                .child(preview_bio),
                                        )
                                    }),
                            ),
                    )
                    .when_some(
                        assets::render_profile_effect_overlay(&active_effect),
                        |el, overlay| el.child(overlay),
                    );
        let typing_val_len = self.typing_text_input.read(cx).value().chars().count();
        let fields = div().flex_1().min_w_0().flex().flex_col().gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_xs().text_color(t.ink_secondary).child("Display Name"))
                    .child(self.display_name_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_xs().text_color(t.ink_secondary).child("Pronouns"))
                    .child(self.pronouns_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_xs().text_color(t.ink_secondary).child("About Me"))
                    .child(self.bio_input.clone()),
            )
            .child(
                div()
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
                                    .text_color(t.ink_secondary)
                                    .child("Typing Indicator Text (leave empty for default)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child(format!("{typing_val_len}/20")),
                            ),
                    )
                    .child(self.typing_text_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(Self::section_heading("ONLINE STATUS", t))
                    .child(div().flex().gap(px(8.0)).children(
                        [("online", "Online"), ("idle", "Idle"), ("dnd", "Do Not Disturb")]
                            .into_iter()
                            .map(|(status, label)| {
                                let active = self.user.user.status == status;
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .border_1()
                                    .border_color(if active { t.primary } else { t.border })
                                    .bg(if active { t.primary_soft } else { t.surface_2 })
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .text_color(t.ink)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.user.user.status = status.to_string();
                                            cx.emit(SettingsEvent::StatusChanged(status.to_string()));
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w(px(7.0))
                                            .h(px(7.0))
                                            .rounded_full()
                                            .bg(t.status_color(status)),
                                    )
                                    .child(label)
                            }),
                    )),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(Self::section_heading("ACCENT COLOR", t))
                            .when_some(accent, |el, c| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child(format!("#{c:06x}")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_secondary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.accent_color = None;
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Clear"),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(ACCENT_PRESETS.iter().copied().map(|hex| {
                                let selected = accent == Some(hex);
                                div()
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .bg(rgb(hex))
                                    .border_2()
                                    .border_color(if selected { t.ink } else { t.border })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.accent_color = Some(hex);
                                            cx.notify();
                                        }),
                                    )
                            })),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(Self::section_heading("NAME COLOR & GRADIENT", t))
                            .when(name_c.is_some(), |el| {
                                let desc = match (name_c, name_end) {
                                    (Some(a), Some(b)) => format!("#{a:06x} → #{b:06x}"),
                                    (Some(a), None) => format!("#{a:06x}"),
                                    _ => String::new(),
                                };
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(div().text_xs().text_color(t.ink_muted).child(desc))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_secondary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.name_color = None;
                                                        this.name_color_end = None;
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Clear"),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(ACCENT_PRESETS.iter().copied().map(|hex| {
                                let selected = name_c == Some(hex) && name_end.is_none();
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .bg(rgb(hex))
                                    .border_2()
                                    .border_color(if selected { t.ink } else { t.border })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.name_color = Some(hex);
                                            this.name_color_end = None;
                                            cx.notify();
                                        }),
                                    )
                            })),
                    )
                    .child(div().text_xs().text_color(t.ink_muted).child("Gradient Presets"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(NAME_GRADIENTS.iter().copied().map(|(from, to)| {
                                let selected = name_c == Some(from) && name_end == Some(to);
                                div()
                                    .w(px(44.0))
                                    .h(px(22.0))
                                    .overflow_hidden()
                                    .border_2()
                                    .border_color(if selected { t.ink } else { t.border })
                                    .flex()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.name_color = Some(from);
                                            this.name_color_end = Some(to);
                                            cx.notify();
                                        }),
                                    )
                                    .child(div().flex_1().h_full().bg(rgb(from)))
                                    .child(div().flex_1().h_full().bg(rgb(to)))
                            })),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(Self::section_heading("PROFILE EFFECT", t))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child(effect_marker_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(PROFILE_EFFECTS.iter().copied().map(|(id, name, desc, dot)| {
                                let selected = active_effect == id;
                                div()
                                    .w(px(192.0))
                                    .bg(if selected { t.surface_3 } else { t.surface_1 })
                                    .border_1()
                                    .border_color(if selected { t.primary } else { t.border })
                                    .p(px(8.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.profile_effect = id.to_string();
                                            this.profile_css =
                                                set_profile_effect_in_css(&this.profile_css, id);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .w(px(8.0))
                                                            .h(px(8.0))
                                                            .bg(rgb(dot)),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(t.ink)
                                                            .child(name),
                                                    ),
                                            )
                                            .when(selected, |el| {
                                                el.child(assets::icon("check", 13.0, t.primary.into()))
                                            }),
                                    )
                                    .child(div().text_xs().text_color(t.ink_muted).child(desc))
                            })),
                    ),
            )
            .child(
                div()
                    .px(px(16.0))
                    .py(px(8.0))
                    .bg(t.primary)
                    .text_color(t.ink_on_primary)
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .w(px(156.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_profile(cx)),
                    )
                    .child(assets::icon("check", 14.0, t.ink_on_primary.into()))
                    .child(if self.busy { "Saving..." } else { "Save Profile" }),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(Self::section_heading("COMMUNITY TAG", t))
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_muted)
                            .child("Display a joined server's tag pill next to your name across messages and profiles."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child({
                                let is_none = equipped_tag_server.is_none();
                                div()
                                    .w(px(192.0))
                                    .bg(if is_none { t.surface_3 } else { t.surface_1 })
                                    .border_1()
                                    .border_color(if is_none { t.primary } else { t.border })
                                    .p(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.equip_community_tag(None, cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink)
                                                    .child("None"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("No tag displayed"),
                                            ),
                                    )
                                    .when(is_none, |el| {
                                        el.child(assets::icon("check", 13.0, t.primary.into()))
                                    })
                            })
                            .children(available_tags.into_iter().map(|srv| {
                                let sid = srv.id.clone();
                                let tag_text = srv.community_tag.clone().unwrap_or_default();
                                let icon_name = assets::community_tag_icon_name(
                                    srv.community_tag_icon.as_deref().unwrap_or("star"),
                                );
                                let selected = equipped_tag_server.as_deref() == Some(srv.id.as_str());
                                div()
                                    .w(px(192.0))
                                    .bg(if selected { t.surface_3 } else { t.surface_1 })
                                    .border_1()
                                    .border_color(if selected { t.primary } else { t.border })
                                    .p(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.equip_community_tag(Some(sid.clone()), cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .min_w(px(0.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink)
                                                    .child(srv.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .text_xs()
                                                    .text_color(t.ink_secondary)
                                                    .child(assets::icon(
                                                        icon_name,
                                                        12.0,
                                                        t.ink_secondary.into(),
                                                    ))
                                                    .child(tag_text),
                                            ),
                                    )
                                    .when(selected, |el| {
                                        el.child(assets::icon("check", 13.0, t.primary.into()))
                                    })
                            })),
                    ),
            );
        let layout = div().w_full().max_w(px(900.)).mx_auto().flex().gap(px(20.));
        if wide { layout.items_start().child(fields).child(preview) }
        else { layout.flex_col().child(preview).child(fields) }
    }

    fn render_appearance_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let active_id = self.config.theme_id.as_str();
        let active_name = BUILTIN_THEMES
            .iter()
            .find(|(k, _)| *k == active_id)
            .map(|(_, v)| *v)
            .unwrap_or("Oranges.lt Obsidian");
        let active_swatches = Theme::swatches(active_id);

        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(2.0))
                                    .children(active_swatches.into_iter().map(|hex| {
                                        div()
                                            .w(px(8.0))
                                            .h(px(24.0))
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .bg(rgb(hex))
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child(active_name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child(Theme::description(active_id)),
                                    ),
                            ),
                    )
                    .when(active_id != "dark", |el| {
                        el.child(
                            div()
                                .px(px(10.0))
                                .py(px(5.0))
                                .bg(t.surface_3)
                                .border_1()
                                .border_color(t.border_strong)
                                .text_xs()
                                .text_color(t.ink)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.select_theme("dark", cx);
                                    }),
                                )
                                .child("Reset to Default Dark"),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(Self::section_heading("BUILT-IN THEMES", t))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child(format!("{} PRESETS", BUILTIN_THEMES.len())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .children(BUILTIN_THEMES.iter().copied().map(|(id, name)| {
                                let selected = active_id == id;
                                let swatches = Theme::swatches(id);
                                div()
                                    .w(px(300.0))
                                    .bg(if selected { t.surface_3 } else { t.surface_2 })
                                    .border_1()
                                    .border_color(if selected { t.primary } else { t.border })
                                    .p(px(10.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.select_theme(id, cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(t.ink)
                                                    .child(name),
                                            )
                                            .when(selected, |el| {
                                                el.child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .bg(t.primary)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .child("Active"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child(Theme::description(id)),
                                    )
                                    .child(div().flex().gap(px(4.0)).children(
                                        swatches.into_iter().map(|hex| {
                                            div()
                                                .flex_1()
                                                .h(px(12.0))
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .bg(rgb(hex))
                                        }),
                                    ))
                            })),
                    ),
            )
    }

    fn render_appearance(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = self.config.compact_mode || self.config.message_density == "compact";
        div().max_w(px(640.)).flex().flex_col().gap(px(16.))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.ink)
                                    .child("Message Density"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("Compact tightens vertical spacing between messages."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .border_1()
                                    .border_color(if !compact { t.primary } else { t.border_strong })
                                    .bg(if !compact { t.primary } else { t.surface_3 })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if !compact {
                                        t.ink_on_primary
                                    } else {
                                        t.ink_secondary
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_config_toggle(
                                                "Message density set to Cozy.",
                                                |c| {
                                                    c.compact_mode = false;
                                                    c.message_density = "cozy".to_string();
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("Cozy"),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .border_1()
                                    .border_color(if compact { t.primary } else { t.border_strong })
                                    .bg(if compact { t.primary } else { t.surface_3 })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if compact {
                                        t.ink_on_primary
                                    } else {
                                        t.ink_secondary
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_config_toggle(
                                                "Message density set to Compact.",
                                                |c| {
                                                    c.compact_mode = true;
                                                    c.message_density = "compact".to_string();
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("Compact"),
                            ),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(Self::section_heading("SERVER BASE URL", t))
                    .child(self.server_url_input.clone())
                    .child(
                        div()
                            .px(px(14.0))
                            .py(px(7.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_xs()
                            .text_color(t.ink)
                            .w(px(136.0))
                            .text_center()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.save_server_url(cx)),
                            )
                            .child("Save Server URL"),
                    ),
            )
    }

    fn render_accessibility(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let current_scale = self.config.font_scale;
        let is_compact = self.config.message_density == "compact" || self.config.compact_mode;

        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(t.ink)
                                            .child("Font Scale"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child("Adjust message and interface text scaling."),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink)
                                    .child(format!("{}%", (current_scale * 100.0).round() as i32)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(FONT_SCALE_OPTIONS.iter().copied().map(|(val, label)| {
                                let active = (current_scale - val).abs() < 0.02;
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .border_1()
                                    .border_color(if active { t.primary } else { t.border_strong })
                                    .bg(if active { t.primary } else { t.surface_3 })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if active {
                                        t.ink_on_primary
                                    } else {
                                        t.ink_secondary
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.save_config_toggle(
                                                "Font scale updated.",
                                                move |c| c.font_scale = val,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(label)
                            })),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.ink)
                                    .child("Message Density"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("Switch between spacious Cozy messages and denser Compact rows."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .border_1()
                                    .border_color(if !is_compact { t.primary } else { t.border_strong })
                                    .bg(if !is_compact { t.primary } else { t.surface_3 })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if !is_compact {
                                        t.ink_on_primary
                                    } else {
                                        t.ink_secondary
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_config_toggle(
                                                "Message density set to Cozy.",
                                                |c| {
                                                    c.message_density = "cozy".to_string();
                                                    c.compact_mode = false;
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("Cozy"),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .border_1()
                                    .border_color(if is_compact { t.primary } else { t.border_strong })
                                    .bg(if is_compact { t.primary } else { t.surface_3 })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if is_compact {
                                        t.ink_on_primary
                                    } else {
                                        t.ink_secondary
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.save_config_toggle(
                                                "Message density set to Compact.",
                                                |c| {
                                                    c.message_density = "compact".to_string();
                                                    c.compact_mode = true;
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("Compact"),
                            ),
                    ),
            )
            .child(Self::toggle_row(
                "Reduced Motion",
                "Minimize animations and transitions across the interface.",
                self.config.reduced_motion,
                t,
                |this, _, _, cx| {
                    let next = !this.config.reduced_motion;
                    this.save_config_toggle(
                        if next {
                            "Reduced motion enabled."
                        } else {
                            "Reduced motion disabled."
                        },
                        move |c| c.reduced_motion = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(Self::toggle_row(
                "High Contrast",
                "Strengthen border contrast and text separation for legibility.",
                self.config.high_contrast,
                t,
                |this, _, _, cx| {
                    let next = !this.config.high_contrast;
                    this.save_config_toggle(
                        if next {
                            "High contrast enabled."
                        } else {
                            "High contrast disabled."
                        },
                        move |c| c.high_contrast = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(Self::toggle_row(
                "Underline Links",
                "Always display underlines on clickable links inside messages.",
                self.config.underline_links,
                t,
                |this, _, _, cx| {
                    let next = !this.config.underline_links;
                    this.save_config_toggle(
                        if next {
                            "Underline links enabled."
                        } else {
                            "Underline links disabled."
                        },
                        move |c| c.underline_links = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(Self::toggle_row(
                "Send on Enter",
                "Press Enter to send messages (when off, use Ctrl+Enter to send).",
                self.config.send_on_enter,
                t,
                |this, _, _, cx| {
                    let next = !this.config.send_on_enter;
                    this.save_config_toggle(
                        if next {
                            "Send on Enter enabled."
                        } else {
                            "Send on Enter disabled."
                        },
                        move |c| c.send_on_enter = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(
                div()
                    .pt(px(4.0))
                    .flex()
                    .child(
                        div()
                            .px(px(14.0))
                            .py(px(7.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.ink)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.save_config_toggle(
                                        "Accessibility settings reset to defaults.",
                                        |c| {
                                            c.font_scale = 1.0;
                                            c.message_density = "cozy".to_string();
                                            c.compact_mode = false;
                                            c.reduced_motion = false;
                                            c.high_contrast = false;
                                            c.underline_links = false;
                                            c.send_on_enter = true;
                                        },
                                        cx,
                                    );
                                }),
                            )
                            .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                            .child("Reset to Defaults"),
                    ),
            )
    }

    fn render_security_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let two_fa = self
            .totp_status
            .as_ref()
            .map(|s| s.enabled)
            .unwrap_or_else(|| self.user.two_factor_enabled.unwrap_or(false));
        let backup_remaining = self
            .totp_status
            .as_ref()
            .map(|s| s.backup_codes_remaining)
            .unwrap_or(0);
        let has_pw = self.user.has_password.unwrap_or(true);
        let lockdown = self.user.lockdown.unwrap_or(false);
        let web_url = self.config.server_url.clone();
        let method_card = |icon_name: &'static str,
                           title: &'static str,
                           tag: &'static str,
                           status_label: String,
                           active: bool,
                           desc: &'static str| {
            div()
                .bg(t.surface_2)
                .border_1()
                .border_color(if active { t.border_strong } else { t.border })
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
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
                                .gap(px(8.0))
                                .child(assets::icon(
                                    icon_name,
                                    15.0,
                                    if active { t.ink.into() } else { t.ink_muted.into() },
                                ))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .bg(t.surface_3)
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child(tag),
                                ),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .bg(t.surface_3)
                                .border_1()
                                .border_color(if active { t.success } else { t.border_strong })
                                .text_xs()
                                .text_color(if active { t.success } else { t.ink_secondary })
                                .child(status_label),
                        ),
                )
                .child(div().text_xs().text_color(t.ink_secondary).child(desc))
        };

        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(14.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(assets::icon(
                                if two_fa { "shield-check" } else { "shield-alert" },
                                20.0,
                                if two_fa { t.success.into() } else { t.warning.into() },
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child(if two_fa {
                                                "Two-Factor Authentication Enabled"
                                            } else {
                                                "Two-Factor Authentication Not Enrolled"
                                            }),
                                    )
                                    .child(div().text_xs().text_color(t.ink_muted).child(format!(
                                        "Account: {} · Password: {} · Lockdown: {}",
                                        self.user.email,
                                        if has_pw { "Set" } else { "Passkey / OAuth only" },
                                        if lockdown { "Active" } else { "Off" }
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(t.ink)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.refresh_account(cx);
                                            this.load_security_data(cx);
                                        }),
                                    )
                                    .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                                    .child(if self.busy || self.sessions_loading {
                                        "Refreshing..."
                                    } else {
                                        "Refresh"
                                    }),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            open_external_url(&web_url);
                                            this.status_msg = Some(
                                                "Opened OrangChat Web to manage passkeys & security."
                                                    .into(),
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(assets::icon(
                                        "external-link",
                                        12.0,
                                        t.ink_secondary.into(),
                                    ))
                                    .child("Open Web"),
                            ),
                    ),
            )
            .child(Self::section_heading("AUTHENTICATOR APP (TOTP)", t))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_secondary)
                            .child(if two_fa {
                                format!(
                                    "TOTP is active (Google Authenticator / Ente Auth). Backup codes remaining: {backup_remaining}."
                                )
                            } else {
                                "Enroll Google Authenticator, Ente Auth, or any RFC 6238 TOTP app right here.".to_string()
                            }),
                    )
                    .when(has_pw, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child("Account Password"),
                                )
                                .child(self.totp_password_input.clone()),
                        )
                    })
                    .when(!two_fa && self.totp_setup.is_none(), |el| {
                        el.child(
                            div()
                                .flex()
                                .child(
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
                                            cx.listener(|this, _, _, cx| this.start_totp_setup(cx)),
                                        )
                                        .child(if self.totp_busy {
                                            "Starting Setup..."
                                        } else {
                                            "Set Up Authenticator 2FA"
                                        }),
                                ),
                        )
                    })
                    .when_some(self.totp_setup.clone(), |el, setup| {
                        let secret_copy = setup.secret.clone();
                        let uri_copy = setup.otpauth_url.clone();
                        el.child(
                            div()
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(t.border_strong)
                                .p(px(10.0))
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .child("Step 1: Add secret key to Google Auth / Ente Auth"),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_xs()
                                        .text_color(t.ink)
                                        .child(format!("Secret: {}", setup.secret)),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child(setup.otpauth_url),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .px(px(10.0))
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
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                secret_copy.clone(),
                                                            ),
                                                        );
                                                        this.status_msg =
                                                            Some("TOTP secret copied.".into());
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Copy Secret"),
                                        )
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(4.0))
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
                                                            ClipboardItem::new_string(
                                                                uri_copy.clone(),
                                                            ),
                                                        );
                                                        this.status_msg =
                                                            Some("otpauth:// URI copied.".into());
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Copy otpauth:// URI"),
                                        ),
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
                                        .text_color(t.ink_muted)
                                        .child("Step 2: Enter 6-digit verification code"),
                                )
                                .child(self.totp_code_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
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
                                                this.confirm_enable_totp(cx);
                                            }),
                                        )
                                        .child(if self.totp_busy {
                                            "Verifying..."
                                        } else {
                                            "Verify & Enable 2FA"
                                        }),
                                )
                                .child(
                                    div()
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.totp_setup = None;
                                                cx.notify();
                                            }),
                                        )
                                        .child("Cancel"),
                                ),
                        )
                    })
                    .when(two_fa, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child("Authenticator or Backup Code"),
                                )
                                .child(self.totp_code_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.regenerate_totp_backup_codes(cx);
                                            }),
                                        )
                                        .child(if self.totp_busy {
                                            "Working..."
                                        } else {
                                            "Regenerate 10 Backup Codes"
                                        }),
                                )
                                .child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.danger)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.danger)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.confirm_disable_totp(cx);
                                            }),
                                        )
                                        .child("Disable 2FA"),
                                ),
                        )
                    }),
            )
            .when(!self.totp_backup_codes.is_empty(), |el| {
                let all_codes = self.totp_backup_codes.join("\n");
                el.child(
                    div()
                        .bg(t.surface_1)
                        .border_1()
                        .border_color(t.border_strong)
                        .p(px(14.0))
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
                                        .child("GENERATED BACKUP CODES (STORE SAFELY)"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                .bg(t.primary)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                all_codes.clone(),
                                                            ),
                                                        );
                                                        this.status_msg =
                                                            Some("Backup codes copied.".into());
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Copy All"),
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
                                                    cx.listener(|this, _, _, cx| {
                                                        this.totp_backup_codes.clear();
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Dismiss"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(self.totp_backup_codes.iter().map(|c| {
                                    div()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_xs()
                                        .text_color(t.ink)
                                        .child(c.clone())
                                })),
                        ),
                )
            })
            .child(Self::section_heading("2FA METHODS & APPROVALS", t))
            .child(method_card(
                "key-round",
                "Authenticator App",
                "TOTP · 6-DIGIT",
                if two_fa {
                    format!("Enabled ({backup_remaining} backup codes)")
                } else {
                    "Available".into()
                },
                two_fa,
                "Verify sign-ins with Google Authenticator, Ente Auth, or any RFC 6238 TOTP app.",
            ))
            .child(method_card(
                "smartphone",
                "Mobile Sign-In Approval",
                "ANDROID PUSH PROMPT",
                "Ready".into(),
                true,
                "Approve new Desktop or Web logins directly from a signed-in OrangChat Android device via push prompt or QR scan.",
            ))
    }

    fn render_devices(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let e2ee_status = self.e2ee.as_ref().map(|m| m.status());
        let is_e2ee_ready = matches!(e2ee_status, Some(E2eeStatus::Ready { .. }));
        let is_e2ee_needs_link = matches!(e2ee_status, Some(E2eeStatus::NeedsDeviceLink { .. }));
        let inline_qr = self
            .e2ee_approver_code
            .clone()
            .or_else(|| self.e2ee_enrolment_qr.clone());

        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(Self::section_heading("QR SIGN-IN & DEVICE LINK", t))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(assets::icon("qr-code", 15.0, t.primary.into()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child("Paste & Approve Sign-In QR Code"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("Paste an orangchat://login?token=... code from another device's login screen to approve its sign-in immediately."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(self.qr_login_code_input.clone()),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .bg(t.primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.approve_qr_login(cx)),
                                    )
                                    .child(assets::icon("check", 13.0, t.ink_on_primary.into()))
                                    .child(if self.qr_login_busy {
                                        "Approving..."
                                    } else {
                                        "Approve Sign-In"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .pt(px(10.0))
                            .border_t_1()
                            .border_color(t.border)
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink)
                                                    .child("Link Another Device (E2EE QR)"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("Generate a scannable QR code & copyable link code to pair a new mobile, web, or desktop device."),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .when(is_e2ee_ready, |row| {
                                                row.child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(6.0))
                                                        .bg(t.primary)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.start_e2ee_approver_transfer(cx);
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "qr-code",
                                                            12.0,
                                                            t.ink_on_primary.into(),
                                                        ))
                                                        .child(if self.e2ee_busy {
                                                            "Generating..."
                                                        } else {
                                                            "Show Device Link QR"
                                                        }),
                                                )
                                            })
                                            .when(is_e2ee_needs_link, |row| {
                                                row.child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(6.0))
                                                        .bg(t.primary)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.start_e2ee_enrolment(cx);
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "qr-code",
                                                            12.0,
                                                            t.ink_on_primary.into(),
                                                        ))
                                                        .child(if self.e2ee_enrolment_busy {
                                                            "Generating..."
                                                        } else {
                                                            "Show Enrolment QR"
                                                        }),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .bg(t.surface_3)
                                                    .border_1()
                                                    .border_color(t.border_strong)
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .text_xs()
                                                    .text_color(t.ink)
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.tab = SettingsTab::Encryption;
                                                            this.load_e2ee_devices(cx);
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(assets::icon("lock", 12.0, t.ink.into()))
                                                    .child("Open Encryption"),
                                            ),
                                    ),
                            )
                            .when_some(inline_qr, |el, code| {
                                let copy_code = code.clone();
                                let qr_el = qr::render_qr_matrix(
                                    &code,
                                    4.0,
                                    rgb(0x0a0a0a).into(),
                                    rgb(0xffffff).into(),
                                );
                                el.child(
                                    div()
                                        .bg(t.surface_1)
                                        .border_1()
                                        .border_color(t.primary)
                                        .p(px(12.0))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .bg(rgb(0xffffff))
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .p(px(6.0))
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
                                                .text_color(t.ink)
                                                .child(code),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .bg(t.primary)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink_on_primary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                cx.write_to_clipboard(
                                                                    ClipboardItem::new_string(
                                                                        copy_code.clone(),
                                                                    ),
                                                                );
                                                                this.status_msg = Some(
                                                                    "Device link code copied."
                                                                        .into(),
                                                                );
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child(assets::icon(
                                                            "copy",
                                                            12.0,
                                                            t.ink_on_primary.into(),
                                                        ))
                                                        .child("Copy Code"),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.border_strong)
                                                        .text_xs()
                                                        .text_color(t.ink_secondary)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.tab = SettingsTab::Encryption;
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child("Manage Pairing in Encryption ->"),
                                                ),
                                        ),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_heading("ACTIVE SESSIONS", t))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(4.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_xs()
                            .text_color(t.danger)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.revoke_other_sessions(cx)),
                            )
                            .child("Revoke Other Sessions"),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when(self.sessions_loading && self.sessions.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Loading active sessions..."),
                        )
                    })
                    .when(!self.sessions_loading && self.sessions.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("No active sessions reported."),
                        )
                    })
                    .children(self.sessions.iter().map(|s| {
                        let sid = s.id.clone();
                        let revoking = self.revoking_session_id.as_deref() == Some(s.id.as_str());
                        let ua = s
                            .user_agent
                            .as_deref()
                            .filter(|v| !v.trim().is_empty())
                            .unwrap_or("OrangChat Session")
                            .chars()
                            .take(64)
                            .collect::<String>();
                        let meta = format!(
                            "{}{}",
                            s.ip.as_deref().unwrap_or("Unknown IP"),
                            s.last_seen_at
                                .as_deref()
                                .or(s.created_at.as_deref())
                                .map(|d| format!(" · {}", d.get(0..16).unwrap_or(d).replace('T', " ")))
                                .unwrap_or_default()
                        );
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(if s.current { t.border_strong } else { t.border })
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
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(t.ink)
                                                    .child(ua),
                                            )
                                            .when(s.current, |r| {
                                                r.child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.success)
                                                        .text_xs()
                                                        .text_color(t.success)
                                                        .child("Current"),
                                                )
                                            }),
                                    )
                                    .child(div().text_xs().text_color(t.ink_muted).child(meta)),
                            )
                            .when(!s.current, |row| {
                                row.child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .text_xs()
                                        .text_color(t.danger)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.revoke_session(sid.clone(), cx);
                                            }),
                                        )
                                        .child(if revoking { "Revoking..." } else { "Revoke" }),
                                )
                            })
                    })),
            )
    }

    fn render_ecosystem_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_xs()
                    .text_color(t.ink_muted)
                    .child("Configure native integrations with the Oranges.lt suite. Preferences are saved locally and applied immediately."),
            )
            .child(Self::ecosystem_card(
                "music",
                "OrangPlayer",
                "RICH PRESENCE",
                "Broadcast live Now Playing track metadata to your OrangChat profile and status.",
                Some(self.config.orangplayer_presence),
                None,
                None,
                t,
                Some(Box::new(|this, _, _, cx| {
                    let next = !this.config.orangplayer_presence;
                    platform::set_media_presence_enabled(next);
                    this.save_config_toggle(
                        if next {
                            "OrangPlayer Rich Presence enabled."
                        } else {
                            "OrangPlayer Rich Presence disabled."
                        },
                        move |c| c.orangplayer_presence = next,
                        cx,
                    );
                })),
                cx,
            ))
            .child(Self::ecosystem_card(
                "list-todo",
                "OrangTask",
                "TASK WORKSPACE",
                "Launch task.oranges.lt or right-click any message and pick \"Add as a Task\" to send it straight to your board.",
                None,
                Some("Open task.oranges.lt"),
                Some("https://task.oranges.lt/"),
                t,
                None,
                cx,
            ))
            .child(Self::ecosystem_card(
                "calculator",
                "OrangCalc",
                "INLINE MATH",
                "Show a live inline math calculation popup above the message composer as you type expressions.",
                Some(self.config.orangcalc_popup),
                Some("OrangCalc GitHub"),
                Some("https://github.com/Orang-Studio/OrangCalc"),
                t,
                Some(Box::new(|this, _, _, cx| {
                    let next = !this.config.orangcalc_popup;
                    this.save_config_toggle(
                        if next {
                            "OrangCalc inline math popup enabled."
                        } else {
                            "OrangCalc inline math popup disabled."
                        },
                        move |c| c.orangcalc_popup = next,
                        cx,
                    );
                })),
                cx,
            ))
            .child(Self::ecosystem_card(
                "download",
                "InstaDownload",
                "MEDIA CONVERT",
                "Offer a clean-convert popup when pasting Instagram Reel or video links into the composer.",
                Some(self.config.instadownload_popup),
                Some("InstaDownload GitHub"),
                Some("https://github.com/Orang-Studio/InstaDownload"),
                t,
                Some(Box::new(|this, _, _, cx| {
                    let next = !this.config.instadownload_popup;
                    this.save_config_toggle(
                        if next {
                            "InstaDownload popup enabled."
                        } else {
                            "InstaDownload popup disabled."
                        },
                        move |c| c.instadownload_popup = next,
                        cx,
                    );
                })),
                cx,
            ))
            .child(Self::ecosystem_card(
                "send",
                "OrangMove",
                "FILE TRANSFER",
                "Enable OrangMove large expiring file transfer attribution and quick preview cards.",
                Some(self.config.orangmove_popup),
                Some("Open move.oranges.lt"),
                Some("https://move.oranges.lt/"),
                t,
                Some(Box::new(|this, _, _, cx| {
                    let next = !this.config.orangmove_popup;
                    this.save_config_toggle(
                        if next {
                            "OrangMove transfer integration enabled."
                        } else {
                            "OrangMove transfer integration disabled."
                        },
                        move |c| c.orangmove_popup = next,
                        cx,
                    );
                })),
                cx,
            ))
            .child(Self::ecosystem_card(
                "chess",
                "OrangMate",
                "CHESS ANALYZER",
                "Render interactive PGN/FEN chess analyzer cards and open positions in OrangMate.",
                Some(self.config.orangmate_embeds),
                Some("Open mate.oranges.lt"),
                Some("https://mate.oranges.lt/"),
                t,
                Some(Box::new(|this, _, _, cx| {
                    let next = !this.config.orangmate_embeds;
                    this.save_config_toggle(
                        if next {
                            "OrangMate chess embeds enabled."
                        } else {
                            "OrangMate chess embeds disabled."
                        },
                        move |c| c.orangmate_embeds = next,
                        cx,
                    );
                })),
                cx,
            ))
    }

    fn render_about_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let info_row = |label: &'static str, value: String| {
            div()
                .py(px(8.0))
                .border_b_1()
                .border_color(t.border)
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(t.ink_secondary).child(label))
                .child(div().text_xs().text_color(t.ink).child(value))
        };
        let link_row = |label: &'static str, url: &'static str, cx: &mut Context<Self>| {
            div()
                .bg(t.surface_2)
                .border_1()
                .border_color(t.border)
                .px(px(12.0))
                .py(px(9.0))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        open_external_url(url);
                        this.status_msg = Some(format!("Opened {url}"));
                        cx.notify();
                    }),
                )
                .child(div().text_sm().text_color(t.ink).child(label))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().text_xs().text_color(t.ink_muted).child(url))
                        .child(assets::icon("external-link", 12.0, t.ink_muted.into())),
                )
        };

        div()
            .max_w(px(580.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(assets::app_logo(22.0))
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child(format!("OrangChat v{}", env!("CARGO_PKG_VERSION"))),
                            )
                            .when(self.config.developer_mode, |el| {
                                el.child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .child("DEV MODE"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_secondary)
                            .child("Fast, native Rust + GPUI desktop client for the Oranges.lt ecosystem."),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .px(px(14.0))
                    .py(px(4.0))
                    .flex()
                    .flex_col()
                    .child(info_row("Version", format!("v{}", env!("CARGO_PKG_VERSION"))))
                    .child(info_row("Client", "Native Desktop (GPUI)".into()))
                    .child(info_row("Platform", std::env::consts::OS.to_string()))
                    .child(info_row("Theme Preset", self.config.theme_id.clone()))
                    .child(info_row("Server", self.config.server_url.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(Self::section_heading("LINKS", t))
                    .child(link_row("Oranges.lt", "https://oranges.lt", cx))
                    .child(link_row("OrangChat Web", "https://chat.oranges.lt", cx))
                    .child(link_row(
                        "Source Repository",
                        "https://github.com/Orang-Studio/OrangChat",
                        cx,
                    )),
            )
    }

    fn format_device_timestamp(raw: &str) -> String {
        if raw.trim().is_empty() {
            return "Never".to_string();
        }
        raw.get(0..16).unwrap_or(raw).replace('T', " ")
    }

    fn device_platform_icon(platform: &str) -> &'static str {
        match platform.to_ascii_lowercase().as_str() {
            "android" | "ios" | "mobile" => "smartphone",
            "desktop" | "linux" | "windows" | "macos" => "monitor",
            _ => "globe",
        }
    }

    fn render_encryption_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(e2ee) = self.e2ee.as_ref() else {
            return div()
                .max_w(px(640.0))
                .bg(t.surface_2)
                .border_1()
                .border_color(t.border)
                .p(px(16.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(assets::icon("shield-alert", 20.0, t.warning.into()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.ink)
                                .child("Encryption Manager Unavailable"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("End-to-end encryption has not been attached to this settings view yet."),
                        ),
                );
        };

        let status = e2ee.status();
        let current_device_id = e2ee.device_id();
        let active_sas = e2ee.active_transfer_sas();
        let is_ready = matches!(status, E2eeStatus::Ready { .. });
        let display_devices: Vec<E2eeDevice> = if !self.e2ee_devices.is_empty() {
            self.e2ee_devices.clone()
        } else if let E2eeStatus::NeedsDeviceLink { existing_devices } = &status {
            existing_devices.clone()
        } else {
            Vec::new()
        };

        let status_card = match status {
            E2eeStatus::Ready {
                device_id,
                device_count,
            } => {
                let copy_id = device_id.clone();
                let approver_code = self.e2ee_approver_code.clone();
                let approver_hs = self.e2ee_approver_handshake.clone();
                let has_email_token = self.e2ee_email_login_token.is_some();
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(assets::icon("shield-check", 22.0, t.success.into()))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.ink)
                                                    .child("End-to-End Encryption Active"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(format!(
                                                        "P-256 device identity verified · {} linked device{}",
                                                        device_count,
                                                        if device_count == 1 { "" } else { "s" }
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .bg(t.primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.start_e2ee_approver_transfer(cx);
                                        }),
                                    )
                                    .child(assets::icon("qr-code", 13.0, t.ink_on_primary.into()))
                                    .child(if self.e2ee_busy {
                                        "Generating..."
                                    } else {
                                        "Add Another Device"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border)
                            .px(px(10.0))
                            .py(px(8.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child("Current Device ID"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(t.ink)
                                            .child(device_id),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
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
                                                copy_id.clone(),
                                            ));
                                            this.status_msg = Some("Device ID copied.".into());
                                            cx.notify();
                                        }),
                                    )
                                    .child(assets::icon("copy", 12.0, t.ink.into()))
                                    .child("Copy ID"),
                            ),
                    )
                    .child(
                        div()
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border)
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child("Paste Transfer / Enrolment Code"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child("Paste an orangchat:// code from a new device to approve & transfer keys, or a transfer code from another device."),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .child(self.e2ee_transfer_code_input.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(12.0))
                                            .py(px(8.0))
                                            .bg(t.primary)
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink_on_primary)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.accept_e2ee_code(cx);
                                                }),
                                            )
                                            .child(assets::icon(
                                                "key-round",
                                                12.0,
                                                t.ink_on_primary.into(),
                                            ))
                                            .child(if self.e2ee_linking {
                                                "Connecting..."
                                            } else {
                                                "Accept Code"
                                            }),
                                    ),
                            ),
                    )
                    .when_some(approver_code, |el, code| {
                        let code_copy = code.clone();
                        let qr_el = qr::render_qr_matrix(
                            &code,
                            4.0,
                            rgb(0x0a0a0a).into(),
                            rgb(0xffffff).into(),
                        );
                        el.child(
                            div()
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(t.primary)
                                .p(px(12.0))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(assets::icon(
                                                    "qr-code",
                                                    14.0,
                                                    t.primary.into(),
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink)
                                                        .child("Device Transfer QR & Code"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px(px(8.0))
                                                .py(px(4.0))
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
                                                    cx.listener(|this, _, _, cx| {
                                                        this.e2ee_approver_code = None;
                                                        this.e2ee_approver_handshake = None;
                                                        this.e2ee_email_login_token = None;
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "x",
                                                    12.0,
                                                    t.ink_secondary.into(),
                                                ))
                                                .child("Dismiss"),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .justify_center()
                                        .child(
                                            div()
                                                .bg(rgb(0xffffff))
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .p(px(6.0))
                                                .child(qr_el),
                                        ),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.border)
                                        .font_family("Adwaita Mono")
                                        .text_xs()
                                        .text_color(t.ink)
                                        .child(code),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(5.0))
                                                .bg(t.primary)
                                                .flex()
                                                .items_center()
                                                .gap(px(5.0))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                code_copy.clone(),
                                                            ),
                                                        );
                                                        this.status_msg = Some(
                                                            "Transfer code copied.".into(),
                                                        );
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "copy",
                                                    12.0,
                                                    t.ink_on_primary.into(),
                                                ))
                                                .child("Copy Code"),
                                        )
                                        .when(approver_hs.is_none(), |row| {
                                            row.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child("Scan QR or paste code on your new device. Waiting for handshake..."),
                                            )
                                        }),
                                ),
                        )
                    })
                    .when_some(approver_hs, |el, hs| {
                        el.child(
                            div()
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(t.success)
                                .p(px(12.0))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.success)
                                        .p(px(10.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.0))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink)
                                                        .child(format!(
                                                            "Pairing with {} ({})",
                                                            hs.hello.name, hs.hello.platform
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_secondary)
                                                        .child("Confirm this 6-digit SAS code matches on the new device:"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                .bg(t.surface_0)
                                                .border_1()
                                                .border_color(t.success)
                                                .font_family("Adwaita Mono")
                                                .text_base()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.success)
                                                .child(hs.sas),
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
                                                .text_color(t.ink_muted)
                                                .child(if has_email_token {
                                                    "Email verification code sent — enter the 6-digit code from your inbox:"
                                                } else {
                                                    "Enter your 6-digit authenticator (TOTP) code, or request an email code below:"
                                                }),
                                        )
                                        .child(self.e2ee_security_code_input.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                .bg(t.primary)
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.finish_e2ee_approver_transfer(cx);
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "check",
                                                    13.0,
                                                    t.ink_on_primary.into(),
                                                ))
                                                .child(if self.e2ee_busy {
                                                    "Approving..."
                                                } else {
                                                    "Approve & Transfer Keys"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                .bg(t.surface_3)
                                                .border_1()
                                                .border_color(if has_email_token {
                                                    t.success
                                                } else {
                                                    t.border_strong
                                                })
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(t.ink)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.request_e2ee_email_code(cx);
                                                    }),
                                                )
                                                .child(assets::icon("mail", 12.0, t.ink.into()))
                                                .child(if self.e2ee_email_code_busy {
                                                    "Sending..."
                                                } else if has_email_token {
                                                    "Resend Email Code"
                                                } else {
                                                    "Send Email Code"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(6.0))
                                                .bg(t.surface_3)
                                                .border_1()
                                                .border_color(t.border)
                                                .text_xs()
                                                .text_color(t.ink_secondary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.e2ee_approver_handshake = None;
                                                        this.e2ee_email_login_token = None;
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Cancel"),
                                        ),
                                ),
                        )
                    })
            }
            E2eeStatus::NeedsDeviceLink { existing_devices } => {
                let count = existing_devices.len();
                let enrol_qr = self.e2ee_enrolment_qr.clone();
                let enrol_sas = self.e2ee_enrolment_sas.clone().or(active_sas);
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.warning)
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(assets::icon("shield-alert", 22.0, t.warning.into()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child("This device is not linked to your encryption keys yet"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child(format!(
                                                "Paste a transfer code from one of your {} existing linked device{}, or display this device's enrolment QR & code to scan/approve from mobile or web.",
                                                count,
                                                if count == 1 { "" } else { "s" }
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(self.e2ee_transfer_code_input.clone()),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .bg(t.primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.accept_e2ee_code(cx);
                                        }),
                                    )
                                    .child(assets::icon("key-round", 13.0, t.ink_on_primary.into()))
                                    .child(if self.e2ee_linking {
                                        "Linking..."
                                    } else {
                                        "Link This Device"
                                    }),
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
                                    .py(px(7.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.start_e2ee_enrolment(cx);
                                        }),
                                    )
                                    .child(assets::icon("qr-code", 13.0, t.ink.into()))
                                    .child(if self.e2ee_enrolment_busy {
                                        "Waiting for Approver..."
                                    } else {
                                        "Show This Device's Enrolment QR & Code"
                                    }),
                            ),
                    )
                    .when_some(enrol_qr, |el, code| {
                        let code_copy = code.clone();
                        let qr_el = qr::render_qr_matrix(
                            &code,
                            4.0,
                            rgb(0x0a0a0a).into(),
                            rgb(0xffffff).into(),
                        );
                        el.child(
                            div()
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(t.primary)
                                .p(px(12.0))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(assets::icon("qr-code", 14.0, t.primary.into()))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink)
                                                        .child("This Device's Enrolment QR & Code"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px(px(8.0))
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
                                                        this.e2ee_enrolment_qr = None;
                                                        this.e2ee_enrolment_sas = None;
                                                        this.e2ee_enrolment_busy = false;
                                                        cx.notify();
                                                    }),
                                                )
                                                .child("Dismiss"),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .justify_center()
                                        .child(
                                            div()
                                                .bg(rgb(0xffffff))
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .p(px(6.0))
                                                .child(qr_el),
                                        ),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(6.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.border)
                                        .font_family("Adwaita Mono")
                                        .text_xs()
                                        .text_color(t.ink)
                                        .child(code),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(5.0))
                                                .bg(t.primary)
                                                .flex()
                                                .items_center()
                                                .gap(px(5.0))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.ink_on_primary)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                code_copy.clone(),
                                                            ),
                                                        );
                                                        this.status_msg = Some(
                                                            "Enrolment code copied.".into(),
                                                        );
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "copy",
                                                    12.0,
                                                    t.ink_on_primary.into(),
                                                ))
                                                .child("Copy Code"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child("Scan on mobile or paste on an already-linked device."),
                                        ),
                                ),
                        )
                    })
                    .when_some(enrol_sas, |el, sas| {
                        el.child(
                            div()
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(t.primary)
                                .p(px(12.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(assets::icon("shield-check", 18.0, t.primary.into()))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.0))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(t.ink)
                                                        .child("Live Verification Code (SAS)"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child("Confirm this 6-digit code matches on your approving device."),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .px(px(14.0))
                                        .py(px(6.0))
                                        .bg(t.surface_0)
                                        .border_1()
                                        .border_color(t.primary)
                                        .font_family("Adwaita Mono")
                                        .text_lg()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.primary)
                                        .child(sas),
                                ),
                        )
                    })
            }
            E2eeStatus::Uninitialized => div()
                .bg(t.surface_2)
                .border_1()
                .border_color(t.border)
                .p(px(16.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(assets::icon("lock", 20.0, t.ink_muted.into()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .child("Encryption Not Initialized"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child("Initialize your P-256 device identity to enable encrypted direct messages."),
                                ),
                        ),
                )
                .child(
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
                            cx.listener(|this, _, _, cx| this.bootstrap_e2ee(cx)),
                        )
                        .child(if self.e2ee_busy {
                            "Initializing..."
                        } else {
                            "Initialize Encryption"
                        }),
                ),
            E2eeStatus::Error(err) => div()
                .bg(t.surface_2)
                .border_1()
                .border_color(t.danger)
                .p(px(16.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .min_w(px(0.0))
                        .flex_1()
                        .child(assets::icon("shield-alert", 20.0, t.danger.into()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.ink)
                                        .child("Encryption Setup Error"),
                                )
                                .child(div().text_xs().text_color(t.danger).child(err)),
                        ),
                )
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .bg(t.surface_3)
                        .border_1()
                        .border_color(t.border_strong)
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_xs()
                        .text_color(t.ink)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.bootstrap_e2ee(cx)),
                        )
                        .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                        .child(if self.e2ee_busy { "Retrying..." } else { "Retry" }),
                ),
        };

        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(status_card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_heading("LINKED DEVICES", t))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(4.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_xs()
                            .text_color(t.ink)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.load_e2ee_devices(cx);
                                }),
                            )
                            .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                            .child(if self.e2ee_devices_loading {
                                "Refreshing..."
                            } else {
                                "Refresh Devices"
                            }),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when(self.e2ee_devices_loading && display_devices.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Loading linked devices..."),
                        )
                    })
                    .when(!self.e2ee_devices_loading && display_devices.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("No encryption devices registered on this account yet."),
                        )
                    })
                    .children(display_devices.into_iter().map(|dev| {
                        let is_current = current_device_id.as_deref() == Some(dev.id.as_str());
                        let is_active = dev.revoked_at.is_none();
                        let revoking =
                            self.e2ee_revoking_device_id.as_deref() == Some(dev.id.as_str());
                        let dev_id = dev.id.clone();
                        let meta = format!(
                            "ID: {} · Last seen: {}",
                            dev.id,
                            Self::format_device_timestamp(&dev.last_seen_at)
                        );
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(if is_current { t.border_strong } else { t.border })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(assets::icon(
                                        Self::device_platform_icon(&dev.platform),
                                        16.0,
                                        if is_active {
                                            t.ink.into()
                                        } else {
                                            t.ink_muted.into()
                                        },
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .min_w(px(0.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(if is_active {
                                                                t.ink
                                                            } else {
                                                                t.ink_muted
                                                            })
                                                            .child(if dev.name.trim().is_empty() {
                                                                "Unnamed Device".to_string()
                                                            } else {
                                                                dev.name.clone()
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(5.0))
                                                            .py(px(1.0))
                                                            .bg(t.surface_3)
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .child(dev.platform.to_uppercase()),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(6.0))
                                                            .py(px(1.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(if is_current || is_active {
                                                                t.success
                                                            } else {
                                                                t.border
                                                            })
                                                            .text_xs()
                                                            .text_color(if is_current || is_active {
                                                                t.success
                                                            } else {
                                                                t.ink_muted
                                                            })
                                                            .child(if is_current {
                                                                "This Device"
                                                            } else if is_active {
                                                                "Active"
                                                            } else {
                                                                "Revoked"
                                                            }),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(meta),
                                            ),
                                    ),
                            )
                            .when(!is_current && is_active && is_ready, |row| {
                                row.child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.danger)
                                        .text_xs()
                                        .text_color(t.danger)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.revoke_e2ee_device(dev_id.clone(), cx);
                                            }),
                                        )
                                        .child(if revoking { "Revoking..." } else { "Revoke" }),
                                )
                            })
                    })),
            )
    }

    fn render_voice_video_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_input = self
            .config
            .audio_input_device
            .as_deref()
            .unwrap_or("default");
        let selected_output = self
            .config
            .audio_output_device
            .as_deref()
            .unwrap_or("default");
        let selected_camera = self
            .config
            .camera_device
            .as_deref()
            .unwrap_or("default");
        let input_vol = self.config.input_volume;
        let output_vol = self.config.output_volume;
        let recording_ptt = self.recording_keybind.as_deref() == Some("__ptt__");

        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_heading("AUDIO & VIDEO DEVICES", t))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(5.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_xs()
                            .text_color(t.ink)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.load_media_devices(cx)),
                            )
                            .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                            .child(if self.media_devices_loading {
                                "Scanning..."
                            } else {
                                "Refresh Devices"
                            }),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(assets::icon("mic", 14.0, t.ink.into()))
                            .child(Self::section_heading("INPUT DEVICE (MICROPHONE)", t)),
                    )
                    .when(self.media_devices_loading && self.audio_inputs.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Detecting microphones..."),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(self.audio_inputs.iter().map(|dev| {
                                let dev_id = dev.id.clone();
                                let dev_label = dev.label.clone();
                                let active = selected_input == dev.id
                                    || (self.config.audio_input_device.is_none() && dev.is_default);
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .bg(if active { t.surface_3 } else { t.surface_1 })
                                    .border_1()
                                    .border_color(if active { t.primary } else { t.border })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            let chosen = if dev_id == "default" {
                                                None
                                            } else {
                                                Some(dev_id.clone())
                                            };
                                            this.save_config_toggle(
                                                "Microphone updated.",
                                                move |c| c.audio_input_device = chosen,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                gpui::FontWeight::SEMIBOLD
                                            } else {
                                                gpui::FontWeight::NORMAL
                                            })
                                            .text_color(t.ink)
                                            .child(dev_label),
                                    )
                                    .when(active, |row| {
                                        row.child(assets::icon("check", 13.0, t.primary.into()))
                                    })
                            })),
                    )
                    .child(
                        div()
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(t.border)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_secondary)
                                            .child("Input Volume"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child(format!("{}%", (input_vol * 100.0).round() as i32)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children(VOLUME_PRESETS.iter().copied().map(|(val, label)| {
                                        let active = (input_vol - val).abs() < 0.03;
                                        div()
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .border_1()
                                            .border_color(if active {
                                                t.primary
                                            } else {
                                                t.border_strong
                                            })
                                            .bg(if active { t.primary } else { t.surface_3 })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if active {
                                                t.ink_on_primary
                                            } else {
                                                t.ink_secondary
                                            })
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.save_config_toggle(
                                                        "Input volume updated.",
                                                        move |c| c.input_volume = val,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(label)
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(assets::icon("volume-2", 14.0, t.ink.into()))
                            .child(Self::section_heading("OUTPUT DEVICE (SPEAKERS)", t)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(self.audio_outputs.iter().map(|dev| {
                                let dev_id = dev.id.clone();
                                let dev_label = dev.label.clone();
                                let active = selected_output == dev.id
                                    || (self.config.audio_output_device.is_none()
                                        && dev.is_default);
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .bg(if active { t.surface_3 } else { t.surface_1 })
                                    .border_1()
                                    .border_color(if active { t.primary } else { t.border })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            let chosen = if dev_id == "default" {
                                                None
                                            } else {
                                                Some(dev_id.clone())
                                            };
                                            this.save_config_toggle(
                                                "Output device updated.",
                                                move |c| c.audio_output_device = chosen,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                gpui::FontWeight::SEMIBOLD
                                            } else {
                                                gpui::FontWeight::NORMAL
                                            })
                                            .text_color(t.ink)
                                            .child(dev_label),
                                    )
                                    .when(active, |row| {
                                        row.child(assets::icon("check", 13.0, t.primary.into()))
                                    })
                            })),
                    )
                    .child(
                        div()
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(t.border)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_secondary)
                                            .child("Output Volume"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.ink)
                                            .child(format!("{}%", (output_vol * 100.0).round() as i32)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children(VOLUME_PRESETS.iter().copied().map(|(val, label)| {
                                        let active = (output_vol - val).abs() < 0.03;
                                        div()
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .border_1()
                                            .border_color(if active {
                                                t.primary
                                            } else {
                                                t.border_strong
                                            })
                                            .bg(if active { t.primary } else { t.surface_3 })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if active {
                                                t.ink_on_primary
                                            } else {
                                                t.ink_secondary
                                            })
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.save_config_toggle(
                                                        "Output volume updated.",
                                                        move |c| c.output_volume = val,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(label)
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(assets::icon("video", 14.0, t.ink.into()))
                            .child(Self::section_heading("CAMERA DEVICE", t)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(self.cameras.iter().map(|dev| {
                                let dev_id = dev.id.clone();
                                let dev_label = dev.label.clone();
                                let active = selected_camera == dev.id
                                    || (self.config.camera_device.is_none() && dev.is_default);
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .bg(if active { t.surface_3 } else { t.surface_1 })
                                    .border_1()
                                    .border_color(if active { t.primary } else { t.border })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            let chosen = if dev_id == "default" {
                                                None
                                            } else {
                                                Some(dev_id.clone())
                                            };
                                            this.save_config_toggle(
                                                "Camera device updated.",
                                                move |c| c.camera_device = chosen,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                gpui::FontWeight::SEMIBOLD
                                            } else {
                                                gpui::FontWeight::NORMAL
                                            })
                                            .text_color(t.ink)
                                            .child(dev_label),
                                    )
                                    .when(active, |row| {
                                        row.child(assets::icon("check", 13.0, t.primary.into()))
                                    })
                            })),
                    ),
            )
            .child(Self::section_heading("CALL BEHAVIOR", t))
            .child(Self::toggle_row(
                "Join Voice Muted",
                "Start muted automatically whenever joining a voice channel or call.",
                self.config.join_muted,
                t,
                |this, _, _, cx| {
                    let next = !this.config.join_muted;
                    this.save_config_toggle(
                        if next {
                            "Join Voice Muted enabled."
                        } else {
                            "Join Voice Muted disabled."
                        },
                        move |c| c.join_muted = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(Self::toggle_row(
                "Join with Camera On",
                "Automatically turn on your selected camera when entering a call.",
                self.config.join_with_video,
                t,
                |this, _, _, cx| {
                    let next = !this.config.join_with_video;
                    this.save_config_toggle(
                        if next {
                            "Join with Camera On enabled."
                        } else {
                            "Join with Camera On disabled."
                        },
                        move |c| c.join_with_video = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(Self::toggle_row(
                "Noise Suppression",
                "Filter background hum, keyboard clicks, and ambient room noise.",
                self.config.noise_suppression,
                t,
                |this, _, _, cx| {
                    let next = !this.config.noise_suppression;
                    this.save_config_toggle(
                        if next {
                            "Noise suppression enabled."
                        } else {
                            "Noise suppression disabled."
                        },
                        move |c| c.noise_suppression = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(Self::toggle_row(
                "Push-to-Talk",
                "Transmit microphone audio only while holding your Push-to-Talk key.",
                self.config.push_to_talk,
                t,
                |this, _, _, cx| {
                    let next = !this.config.push_to_talk;
                    this.save_config_toggle(
                        if next {
                            "Push-to-Talk enabled."
                        } else {
                            "Push-to-Talk disabled."
                        },
                        move |c| c.push_to_talk = next,
                        cx,
                    );
                },
                cx,
            ))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(if recording_ptt { t.primary } else { t.border })
                    .p(px(12.0))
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
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(t.ink)
                                    .child("Push-to-Talk Key"),
                            )
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .bg(t.surface_0)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .font_family("Adwaita Mono")
                                    .text_xs()
                                    .text_color(t.ink)
                                    .child(self.config.push_to_talk_key.to_uppercase()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(self.ptt_key_input.clone()),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.save_ptt_key(cx)),
                                    )
                                    .child("Save Key"),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .bg(if recording_ptt { t.primary } else { t.surface_3 })
                                    .border_1()
                                    .border_color(if recording_ptt {
                                        t.primary
                                    } else {
                                        t.border_strong
                                    })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if recording_ptt {
                                        t.ink_on_primary
                                    } else {
                                        t.ink
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            if this.recording_keybind.as_deref() == Some("__ptt__")
                                            {
                                                this.recording_keybind = None;
                                            } else {
                                                this.recording_keybind =
                                                    Some("__ptt__".to_string());
                                                window.focus(&this.focus_handle, cx);
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(if recording_ptt {
                                        "Press Any Key (ESC cancels)..."
                                    } else {
                                        "Record Key"
                                    }),
                            ),
                    ),
            )
    }

    fn render_connections_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_heading("CONNECT AN ACCOUNT", t))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(4.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_xs()
                            .text_color(t.ink)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.load_connections(cx)),
                            )
                            .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                            .child(if self.connections_loading {
                                "Refreshing..."
                            } else {
                                "Refresh"
                            }),
                    ),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when(
                        self.connections_loading && self.connection_providers.is_empty(),
                        |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("Loading available connection providers..."),
                            )
                        },
                    )
                    .when(
                        !self.connections_loading && self.connection_providers.is_empty(),
                        |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("No OAuth connection providers configured on this server. You can add custom links below."),
                            )
                        },
                    )
                    .when(!self.connection_providers.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(self.connection_providers.iter().map(|prov| {
                                    let key = prov.key.clone();
                                    let label = prov.label.clone();
                                    let label_click = label.clone();
                                    let icon_name = assets::provider_icon_name(&prov.key);
                                    div()
                                        .px(px(12.0))
                                        .py(px(7.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border_strong)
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
                                                this.authorize_connection(
                                                    key.clone(),
                                                    label_click.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(assets::icon(icon_name, 14.0, t.ink.into()))
                                        .child(label)
                                        .child(assets::icon(
                                            "external-link",
                                            11.0,
                                            t.ink_muted.into(),
                                        ))
                                })),
                        )
                    }),
            )
            .child(Self::section_heading("ADD CUSTOM LINK", t))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.ink_muted)
                            .child("Add a personal website, portfolio, or social profile link to show on your profile."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(180.0))
                                    .flex_shrink_0()
                                    .child(self.custom_conn_name_input.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(self.custom_conn_url_input.clone()),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .bg(t.primary)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.add_custom_connection(cx);
                                        }),
                                    )
                                    .child(assets::icon("plus", 12.0, t.ink_on_primary.into()))
                                    .child(if self.connections_busy {
                                        "Adding..."
                                    } else {
                                        "Add"
                                    }),
                            ),
                    ),
            )
            .child(Self::section_heading("LINKED ACCOUNTS", t))
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when(self.connections_loading && self.connections.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("Loading linked accounts..."),
                        )
                    })
                    .when(!self.connections_loading && self.connections.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("No linked accounts yet."),
                        )
                    })
                    .children(self.connections.iter().map(|item| {
                        let vis_id = item.id.clone();
                        let del_id = item.id.clone();
                        let next_vis = !item.visible;
                        let visible = item.visible;
                        let icon_name = if item.provider == "custom" {
                            "link"
                        } else {
                            assets::provider_icon_name(&item.provider)
                        };
                        let url_opt = item.account_url.clone();
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(assets::icon(icon_name, 16.0, t.ink.into()))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .min_w(px(0.0))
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
                                                            .child(item.account_name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(5.0))
                                                            .py(px(1.0))
                                                            .bg(t.surface_3)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .child(item.provider.to_uppercase()),
                                                    )
                                                    .when(item.verified, |b| {
                                                        b.child(assets::icon(
                                                            "badge-check",
                                                            12.0,
                                                            t.success.into(),
                                                        ))
                                                    }),
                                            )
                                            .when_some(url_opt, |col, link| {
                                                let open_link = link.clone();
                                                col.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(move |this, _, _, cx| {
                                                                if let Err(err) =
                                                                    platform::open_external_url(
                                                                        &open_link,
                                                                    )
                                                                {
                                                                    this.error_msg = Some(err);
                                                                    cx.notify();
                                                                }
                                                            }),
                                                        )
                                                        .child(link),
                                                )
                                            }),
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
                                            .bg(if visible { t.primary } else { t.surface_3 })
                                            .border_1()
                                            .border_color(if visible {
                                                t.primary
                                            } else {
                                                t.border_strong
                                            })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if visible {
                                                t.ink_on_primary
                                            } else {
                                                t.ink_secondary
                                            })
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.toggle_connection_visibility(
                                                        vis_id.clone(),
                                                        next_vis,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(if visible {
                                                "Show on Profile: On"
                                            } else {
                                                "Show on Profile: Off"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .bg(t.surface_3)
                                            .border_1()
                                            .border_color(t.danger)
                                            .text_xs()
                                            .text_color(t.danger)
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.delete_connection(del_id.clone(), cx);
                                                }),
                                            )
                                            .child("Disconnect"),
                                    ),
                            )
                    })),
            )
    }

    fn render_keybinds_tab(&self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let defaults = crate::config::default_keybinds();
        div()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_heading("KEYBOARD SHORTCUTS", t))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(5.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.ink)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.recording_keybind = None;
                                    this.save_config_toggle(
                                        "Keybinds reset to defaults.",
                                        |c| c.keybinds = crate::config::default_keybinds(),
                                        cx,
                                    );
                                }),
                            )
                            .child(assets::icon("refresh-cw", 12.0, t.ink.into()))
                            .child("Reset Keybinds to Defaults"),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.ink_muted)
                    .child("Click Record Keybind on any action, then press your desired key combination. Press ESC to cancel recording."),
            )
            .child(
                div()
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(KEYBIND_DEFS.iter().copied().map(|(key, label, desc)| {
                        let is_recording = self.recording_keybind.as_deref() == Some(key);
                        let current = self
                            .config
                            .keybinds
                            .get(key)
                            .or_else(|| defaults.get(key))
                            .cloned()
                            .unwrap_or_else(|| "Unbound".to_string());
                        let action_key = key.to_string();
                        div()
                            .px(px(10.0))
                            .py(px(9.0))
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(if is_recording { t.primary } else { t.border })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(t.ink)
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child(desc),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .bg(t.surface_0)
                                            .border_1()
                                            .border_color(if is_recording {
                                                t.primary
                                            } else {
                                                t.border_strong
                                            })
                                            .font_family("Adwaita Mono")
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if is_recording {
                                                t.primary
                                            } else {
                                                t.ink
                                            })
                                            .child(if is_recording {
                                                "PRESS KEYS...".to_string()
                                            } else {
                                                current.to_uppercase()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .bg(if is_recording { t.primary } else { t.surface_3 })
                                            .border_1()
                                            .border_color(if is_recording {
                                                t.primary
                                            } else {
                                                t.border_strong
                                            })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if is_recording {
                                                t.ink_on_primary
                                            } else {
                                                t.ink
                                            })
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    if this.recording_keybind.as_deref()
                                                        == Some(action_key.as_str())
                                                    {
                                                        this.recording_keybind = None;
                                                    } else {
                                                        this.recording_keybind =
                                                            Some(action_key.clone());
                                                        window.focus(&this.focus_handle, cx);
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child(if is_recording {
                                                "Cancel"
                                            } else {
                                                "Record Keybind"
                                            }),
                                    ),
                            )
                    })),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.needs_initial_focus {
            self.needs_initial_focus = false;
            window.focus(&self.focus_handle, cx);
        }
        if self.tab == SettingsTab::Encryption
            && self.e2ee.is_some()
            && !self.e2ee_devices_loaded
            && !self.e2ee_devices_loading
        {
            self.load_e2ee_devices(cx);
        }
        if self.tab == SettingsTab::VoiceVideo
            && !self.media_devices_loaded
            && !self.media_devices_loading
        {
            self.load_media_devices(cx);
        }
        if self.tab == SettingsTab::Connections
            && !self.connections_loaded
            && !self.connections_loading
        {
            self.load_connections(cx);
        }
        let t = self.theme.for_settings();
        let dm_privacy = self
            .user
            .dm_privacy
            .clone()
            .unwrap_or_else(|| "everyone".into());
        let fr_privacy = self
            .user
            .friend_request_privacy
            .clone()
            .unwrap_or_else(|| "everyone".into());
        let typing_on = self.user.typing_indicators.unwrap_or(true);
        let typing_preview_text = {
            let v = self.typing_text_input.read(cx).value().trim().to_string();
            if v.is_empty() {
                "is typing".to_string()
            } else {
                v
            }
        };
        let typing_char_count = self.typing_text_input.read(cx).value().chars().count();
        let detected_label = match &self.detected_game {
            Some(g) => format!("Playing: {} ({})", g.name, g.id),
            None => "No supported game currently detected".to_string(),
        };

        let nav_group = |title: &'static str| {
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(t.ink_muted)
                .px(px(10.0))
                .pt(px(10.0))
                .pb(px(4.0))
                .child(title)
        };

        let nav_item = |icon_name: &'static str,
                        label: &'static str,
                        tab: SettingsTab,
                        current: SettingsTab,
                        cx: &mut Context<Self>| {
            let active = tab == current;
            let icon_color = if active { t.ink } else { t.ink_secondary };
            div()
                .px(px(10.0))
                .py(px(7.0))
                .border_l_2()
                .border_color(if active { t.primary } else { t.surface_1 })
                .bg(if active { t.surface_3 } else { t.surface_1 })
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_sm()
                .font_weight(if active {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(icon_color)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        this.recording_keybind = None;
                        this.status_msg = None;
                        this.error_msg = None;
                        if tab == SettingsTab::Devices {
                            this.load_security_data(cx);
                        }
                        if tab == SettingsTab::Encryption {
                            this.load_e2ee_devices(cx);
                        }
                        if tab == SettingsTab::VoiceVideo && !this.media_devices_loaded {
                            this.load_media_devices(cx);
                        }
                        if tab == SettingsTab::Connections {
                            this.load_connections(cx);
                        }
                        cx.notify();
                    }),
                )
                .child(assets::icon(icon_name, 15.0, icon_color.into()))
                .child(label)
        };

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .font_family("Adwaita Sans")
            .bg(t.surface_0)
            .flex()
            .child(
                div()
                    .id("settings-navigation")
                    .overflow_y_scroll()
                    .flex_shrink_0()
                    .w(px(216.0))
                    .h_full()
                    .bg(t.surface_1)
                    .border_r_1()
                    .border_color(t.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(nav_group("ACCOUNT"))
                    .child(nav_item(
                        "user-check",
                        "Profile",
                        SettingsTab::Profile,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "link",
                        "Connections",
                        SettingsTab::Connections,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item("gamepad-2", "Activity", SettingsTab::Activity, self.tab, cx))
                    .child(nav_group("PRIVACY & SECURITY"))
                    .child(nav_item(
                        "eye",
                        "Privacy",
                        SettingsTab::Privacy,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "shield-check",
                        "Security & 2FA",
                        SettingsTab::Security,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "lock",
                        "Encryption",
                        SettingsTab::Encryption,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item("monitor", "Devices", SettingsTab::Devices, self.tab, cx))
                    .child(nav_group("APPEARANCE"))
                    .child(nav_item("palette", "Theme", SettingsTab::Themes, self.tab, cx))
                    .child(nav_item("sliders-horizontal", "Appearance", SettingsTab::Appearance, self.tab, cx))
                    .child(nav_item("eye", "Accessibility", SettingsTab::Accessibility, self.tab, cx))
                    .child(nav_item(
                        "plug",
                        "Ecosystem & Integrations",
                        SettingsTab::Ecosystem,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "layers",
                        "Plugins",
                        SettingsTab::Plugins,
                        self.tab,
                        cx,
                    ))
                    .child(nav_group("APPLICATION"))
                    .child(nav_item(
                        "mic",
                        "Voice & Video",
                        SettingsTab::VoiceVideo,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "terminal",
                        "Keybinds",
                        SettingsTab::Keybinds,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "monitor",
                        "Desktop & System",
                        SettingsTab::Desktop,
                        self.tab,
                        cx,
                    ))
                    .child(nav_item(
                        "info",
                        "About",
                        SettingsTab::About,
                        self.tab,
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(
                        div()
                            .border_t_1()
                            .border_color(t.border)
                            .pt(px(8.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(8.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_sm()
                                    .text_color(t.danger)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Logout)),
                                    )
                                    .child(assets::icon("log-out", 15.0, t.danger.into()))
                                    .child("Sign Out"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .px(px(28.0))
                            .py(px(14.0))
                            .bg(t.surface_1)
                            .border_b_1()
                            .border_color(t.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child("SETTINGS"),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink)
                                            .child(match self.tab {
                                                SettingsTab::Profile => "Profile",
                                                SettingsTab::Connections => "Connections",
                                                SettingsTab::Themes => "Theme",
                                                SettingsTab::Devices => "Devices",
                                                SettingsTab::Activity => "Activity",
                                                SettingsTab::Accessibility => "Accessibility",
                                                SettingsTab::Privacy => "Privacy",
                                                SettingsTab::Security => "Security & 2FA",
                                                SettingsTab::Encryption => "Encryption",
                                                SettingsTab::Appearance => "Appearance",
                                                SettingsTab::VoiceVideo => "Voice & Video",
                                                SettingsTab::Keybinds => "Keybinds",
                                                SettingsTab::Ecosystem => "Ecosystem & Integrations",
                                                SettingsTab::Plugins => "Plugins",
                                                SettingsTab::Desktop => "Desktop & System",
                                                SettingsTab::About => "About OrangChat",
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .bg(t.surface_2)
                                    .border_1()
                                    .border_color(t.border_strong)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .text_color(t.ink)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)),
                                    )
                                    .child(assets::icon("x", 13.0, t.ink.into()))
                                    .child("Close (ESC)"),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(28.0))
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .when(self.tab == SettingsTab::Profile, |el| {
                                el.child(self.render_profile_tab(t, f32::from(window.viewport_size().width) >= 1000., cx))
                            })
                            .when(self.tab == SettingsTab::Connections, |el| {
                                el.child(self.render_connections_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::Privacy, |el| {
                                el.child(
                                    div()
                                        .max_w(px(600.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .p(px(12.0))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(t.ink)
                                                        .child("Who can send you Direct Messages"),
                                                )
                                                .child(div().flex().gap(px(8.0)).children(
                                                    [
                                                        ("everyone", "Everyone"),
                                                        ("friends", "Friends Only"),
                                                        ("none", "Nobody"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(val, label)| {
                                                        let active = dm_privacy == val;
                                                        div()
                                                            .px(px(12.0))
                                                            .py(px(6.0))
                                                            .border_1()
                                                            .border_color(if active {
                                                                t.primary
                                                            } else {
                                                                t.border
                                                            })
                                                            .bg(if active {
                                                                t.primary_soft
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .text_xs()
                                                            .text_color(t.ink)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.patch_account_settings(
                                                                        UpdateProfileInput {
                                                                            dm_privacy: Some(
                                                                                val.to_string(),
                                                                            ),
                                                                            ..Default::default()
                                                                        },
                                                                        "DM privacy updated.",
                                                                        cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child(label)
                                                    }),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .p(px(12.0))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(t.ink)
                                                        .child("Who can send you Friend Requests"),
                                                )
                                                .child(div().flex().gap(px(8.0)).children(
                                                    [
                                                        ("everyone", "Everyone"),
                                                        ("mutual", "Mutual Servers"),
                                                        ("none", "Nobody"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(val, label)| {
                                                        let active = fr_privacy == val;
                                                        div()
                                                            .px(px(12.0))
                                                            .py(px(6.0))
                                                            .border_1()
                                                            .border_color(if active {
                                                                t.primary
                                                            } else {
                                                                t.border
                                                            })
                                                            .bg(if active {
                                                                t.primary_soft
                                                            } else {
                                                                t.surface_3
                                                            })
                                                            .text_xs()
                                                            .text_color(t.ink)
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    this.patch_account_settings(
                                                                        UpdateProfileInput {
                                                                            friend_request_privacy:
                                                                                Some(val.to_string()),
                                                                            ..Default::default()
                                                                        },
                                                                        "Friend request privacy updated.",
                                                                        cx,
                                                                    );
                                                                }),
                                                            )
                                                            .child(label)
                                                    }),
                                                )),
                                        )
                                        .child(Self::toggle_row(
                                            "Send Typing Indicators",
                                            "Let others in the channel see when you are typing.",
                                            typing_on,
                                            t,
                                            move |this, _, _, cx| {
                                                this.patch_account_settings(
                                                    UpdateProfileInput {
                                                        typing_indicators: Some(!typing_on),
                                                        ..Default::default()
                                                    },
                                                    "Typing indicator preference updated.",
                                                    cx,
                                                );
                                            },
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .p(px(12.0))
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
                                                                .text_sm()
                                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                                .text_color(t.ink)
                                                                .child("Custom Typing Indicator Text"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(format!("{typing_char_count}/20")),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child(format!(
                                                            "Preview: \"{} {}...\" (leave empty for default \"is typing\")",
                                                            self.user.user.display_name,
                                                            typing_preview_text
                                                        )),
                                                )
                                                .when(typing_on, |box_el| {
                                                    box_el.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(8.0))
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w(px(0.0))
                                                                    .child(self.typing_text_input.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(px(14.0))
                                                                    .py(px(8.0))
                                                                    .bg(t.primary)
                                                                    .text_xs()
                                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                    .text_color(t.ink_on_primary)
                                                                    .cursor_pointer()
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        cx.listener(|this, _, _, cx| {
                                                                            this.save_typing_text(cx);
                                                                        }),
                                                                    )
                                                                    .child(if self.busy {
                                                                        "Saving..."
                                                                    } else {
                                                                        "Save"
                                                                    }),
                                                            ),
                                                    )
                                                })
                                                .when(!typing_on, |box_el| {
                                                    box_el.child(
                                                        div()
                                                            .px(px(10.0))
                                                            .py(px(7.0))
                                                            .bg(t.surface_1)
                                                            .border_1()
                                                            .border_color(t.border)
                                                            .text_xs()
                                                            .text_color(t.ink_muted)
                                                            .child("Enable \"Send Typing Indicators\" above to customize your typing text."),
                                                    )
                                                }),
                                        ),
                                )
                            })
                            .when(self.tab == SettingsTab::Activity, |el| {
                                el.child(div().max_w(px(600.)).flex().flex_col().gap(px(12.))
                                        .child(Self::toggle_row(
                                            "Display Running Game Activity",
                                            "Scans running processes every 15s against games.json and shares your active game.",
                                            self.config.game_presence_enabled,
                                            t,
                                            |this, _, _, cx| this.toggle_game_presence(cx),
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .p(px(12.0))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .child(Self::section_heading(
                                                            "CURRENTLY DETECTED GAME",
                                                            t,
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .text_color(
                                                                    if self.detected_game.is_some() {
                                                                        t.success
                                                                    } else {
                                                                        t.ink_secondary
                                                                    },
                                                                )
                                                                .child(detected_label.clone()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .bg(t.surface_3)
                                                        .border_1()
                                                        .border_color(t.border_strong)
                                                        .text_xs()
                                                        .text_color(t.ink)
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.rescan_game(cx);
                                                            }),
                                                        )
                                                        .child("Rescan Now"),
                                                ),
                                        ),
                                )
                            })
                            .when(self.tab == SettingsTab::Security, |el| {
                                el.child(self.render_security_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::Accessibility, |el| el.child(self.render_accessibility(t, cx)))
                            .when(self.tab == SettingsTab::Devices, |el| el.child(self.render_devices(t, cx)))
                            .when(self.tab == SettingsTab::Appearance, |el| el.child(self.render_appearance(t, cx)))
                            .when(self.tab == SettingsTab::Themes, |el| {
                                el.child(self.render_appearance_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::VoiceVideo, |el| {
                                el.child(self.render_voice_video_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::Keybinds, |el| {
                                el.child(self.render_keybinds_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::Ecosystem, |el| {
                                el.child(self.render_ecosystem_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::Plugins, |el| {
                                el.child(
                                    div()
                                        .max_w(px(640.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(14.0))
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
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
                                                                .text_sm()
                                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                .text_color(t.ink)
                                                                .child("Upload Local Plugin (max 10 MB)"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child("Max size: 10 MB · .js, .mjs, .css, .json, .zip, .ocplugin"),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(self.plugin_path_input.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .px(px(12.0))
                                                                .py(px(8.0))
                                                                .bg(t.surface_3)
                                                                .border_1()
                                                                .border_color(t.border_strong)
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                                .text_color(t.ink)
                                                                .cursor_pointer()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    cx.listener(|this, _, window, cx| {
                                                                        this.browse_plugin_file(window, cx);
                                                                    }),
                                                                )
                                                                .child(if self.browsing_plugin {
                                                                    "Browsing..."
                                                                } else {
                                                                    "Browse…"
                                                                }),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(format!(
                                                                    "Stored locally in {}",
                                                                    crate::config::plugins_dir().display()
                                                                )),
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
                                                                        this.install_plugin(cx);
                                                                    }),
                                                                )
                                                                .child("Install Plugin"),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .p(px(14.0))
                                                .flex()
                                                .flex_col()
                                                .gap(px(10.0))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(t.ink_muted)
                                                        .child(format!(
                                                            "INSTALLED LOCAL PLUGINS ({})",
                                                            self.plugins.len()
                                                        )),
                                                )
                                                .when(self.plugins.is_empty(), |list| {
                                                    list.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(t.ink_secondary)
                                                            .child("No local plugins installed yet. Choose a file above (up to 10 MB) to install one."),
                                                    )
                                                })
                                                .children(self.plugins.iter().map(|plugin| {
                                                    let toggle_id = plugin.id.clone();
                                                    let remove_id = plugin.id.clone();
                                                    let remove_name = plugin.name.clone();
                                                    let enabled = plugin.enabled;
                                                    let meta_line = format!(
                                                        "{} · {}",
                                                        plugin.filename,
                                                        plugins::format_bytes(plugin.size_bytes)
                                                    );
                                                    div()
                                                        .bg(t.surface_1)
                                                        .border_1()
                                                        .border_color(t.border)
                                                        .p(px(10.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(3.0))
                                                                .min_w(px(0.0))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(6.0))
                                                                        .child(
                                                                            div()
                                                                                .text_sm()
                                                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                                                .text_color(t.ink)
                                                                                .child(plugin.name.clone()),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .px(px(6.0))
                                                                                .py(px(1.0))
                                                                                .bg(t.surface_3)
                                                                                .text_xs()
                                                                                .text_color(t.ink_secondary)
                                                                                .child(plugin.kind.to_uppercase()),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .px(px(6.0))
                                                                                .py(px(1.0))
                                                                                .bg(t.surface_3)
                                                                                .text_xs()
                                                                                .text_color(if enabled {
                                                                                    t.success
                                                                                } else {
                                                                                    t.ink_muted
                                                                                })
                                                                                .child(if enabled {
                                                                                    "Enabled"
                                                                                } else {
                                                                                    "Disabled"
                                                                                }),
                                                                        ),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(t.ink_muted)
                                                                        .child(meta_line),
                                                                ),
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
                                                                        .border_1()
                                                                        .border_color(if enabled {
                                                                            t.border_strong
                                                                        } else {
                                                                            t.primary
                                                                        })
                                                                        .bg(if enabled {
                                                                            t.surface_3
                                                                        } else {
                                                                            t.primary
                                                                        })
                                                                        .text_xs()
                                                                        .text_color(if enabled {
                                                                            t.ink
                                                                        } else {
                                                                            t.ink_on_primary
                                                                        })
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(move |this, _, _, cx| {
                                                                                this.toggle_plugin(&toggle_id, cx);
                                                                            }),
                                                                        )
                                                                        .child(if enabled {
                                                                            "Disable"
                                                                        } else {
                                                                            "Enable"
                                                                        }),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px(px(10.0))
                                                                        .py(px(5.0))
                                                                        .border_1()
                                                                        .border_color(t.danger)
                                                                        .bg(t.surface_2)
                                                                        .text_xs()
                                                                        .text_color(t.danger)
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(move |this, _, _, cx| {
                                                                                this.remove_plugin(
                                                                                    &remove_id,
                                                                                    &remove_name,
                                                                                    cx,
                                                                                );
                                                                            }),
                                                                        )
                                                                        .child("Remove"),
                                                                ),
                                                        )
                                                })),
                                        ),
                                )
                            })
                            .when(self.tab == SettingsTab::Desktop, |el| {
                                el.child(
                                    div()
                                        .max_w(px(600.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(12.0))
                                        .child(Self::toggle_row(
                                            "Launch OrangChat on OS Login",
                                            if cfg!(target_os = "linux") {
                                                "Creates ~/.config/autostart/orangchat-desktop.desktop"
                                            } else if cfg!(target_os = "windows") {
                                                "Sets HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\\OrangChatDesktop"
                                            } else {
                                                "OS login autostart"
                                            },
                                            self.config.autostart,
                                            t,
                                            |this, _, _, cx| this.toggle_autostart(cx),
                                            cx,
                                        ))
                                        .child(Self::toggle_row(
                                            "Native Desktop Notifications",
                                            "Show OS notifications when new messages arrive in other channels.",
                                            self.config.notifications_enabled,
                                            t,
                                            |this, _, _, cx| this.toggle_notifications(cx),
                                            cx,
                                        ))
                                        .child(Self::toggle_row(
                                            "Game Presence Detector",
                                            detected_label,
                                            self.config.game_presence_enabled,
                                            t,
                                            |this, _, _, cx| this.toggle_game_presence(cx),
                                            cx,
                                        ))
                                        .child(Self::toggle_row(
                                            "Developer Mode",
                                            "Expose Copy ID actions, raw payload diagnostics, and developer tooling.",
                                            self.config.developer_mode,
                                            t,
                                            |this, _, _, cx| {
                                                let next = !this.config.developer_mode;
                                                this.save_config_toggle(
                                                    if next {
                                                        "Developer Mode enabled."
                                                    } else {
                                                        "Developer Mode disabled."
                                                    },
                                                    move |c| c.developer_mode = next,
                                                    cx,
                                                );
                                            },
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border)
                                                .p(px(14.0))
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
                                                                .text_sm()
                                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                .text_color(t.ink)
                                                                .child(format!(
                                                                    "OrangChat Native Desktop v{}",
                                                                    env!("CARGO_PKG_VERSION")
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .gap(px(8.0))
                                                                .child(
                                                                    div()
                                                                        .px(px(10.0))
                                                                        .py(px(5.0))
                                                                        .bg(t.surface_3)
                                                                        .border_1()
                                                                        .border_color(t.border_strong)
                                                                        .text_xs()
                                                                        .text_color(t.ink)
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(|_, _, _, _| {
                                                                                platform::show_notification(
                                                                                    "OrangChat",
                                                                                    "Native desktop notifications are working!",
                                                                                );
                                                                            }),
                                                                        )
                                                                        .child("Test Notification"),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px(px(10.0))
                                                                        .py(px(5.0))
                                                                        .bg(t.surface_3)
                                                                        .border_1()
                                                                        .border_color(t.border_strong)
                                                                        .text_xs()
                                                                        .text_color(t.ink)
                                                                        .cursor_pointer()
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            cx.listener(|this, _, _, cx| {
                                                                                this.check_updates(cx);
                                                                            }),
                                                                        )
                                                                        .child(if self.checking_updates {
                                                                            "Checking..."
                                                                        } else {
                                                                            "Check for Updates"
                                                                        }),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_secondary)
                                                        .child(format!(
                                                            "Updates: {}",
                                                            self.update_status
                                                                .as_deref()
                                                                .unwrap_or("Not checked yet")
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child(format!(
                                                            "Platform: {} · Screen share: {}",
                                                            std::env::consts::OS,
                                                            platform::screen_share_backend()
                                                        )),
                                                ),
                                        ),
                                )
                            })
                            .when(self.tab == SettingsTab::Encryption, |el| {
                                el.child(self.render_encryption_tab(t, cx))
                            })
                            .when(self.tab == SettingsTab::About, |el| {
                                el.child(self.render_about_tab(t, cx))
                            })
                            .when_some(self.status_msg.clone(), |el, msg| {
                                el.child(
                                    div()
                                        .max_w(px(640.0))
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.success)
                                        .px(px(12.0))
                                        .py(px(8.0))
                                        .text_xs()
                                        .text_color(t.success)
                                        .child(msg),
                                )
                            })
                            .when_some(self.error_msg.clone(), |el, err| {
                                el.child(
                                    div()
                                        .max_w(px(640.0))
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.danger)
                                        .px(px(12.0))
                                        .py(px(8.0))
                                        .text_xs()
                                        .text_color(t.danger)
                                        .child(err),
                                )
                            }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_effect_css_roundtrip() {
        let base = ".oc-pf-body { background: #111; }";
        let with_embers = set_profile_effect_in_css(base, "embers");
        assert!(with_embers.starts_with("/* oc-effect:embers */\n"));
        assert_eq!(extract_profile_effect(&with_embers), "embers");
        let switched = set_profile_effect_in_css(&with_embers, "neon-rain");
        assert!(switched.starts_with("/* oc-effect:neon-rain */\n"));
        assert!(!switched.contains("embers"));
        assert!(switched.contains(".oc-pf-body"));
        let cleared = set_profile_effect_in_css(&switched, "none");
        assert_eq!(cleared, base);
        assert_eq!(extract_profile_effect(&cleared), "none");
    }
}