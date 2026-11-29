use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::theme::ThemeMode;

pub const DEFAULT_SERVER_URL: &str = "https://chat.oranges.lt";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerNotificationPref {
    #[serde(default = "default_notification_level")]
    pub level: String,
    #[serde(default)]
    pub muted_until: Option<i64>,
}

impl Default for ServerNotificationPref {
    fn default() -> Self {
        Self {
            level: default_notification_level(),
            muted_until: None,
        }
    }
}

pub fn default_keybinds() -> HashMap<String, String> {
    HashMap::from([
        ("close_overlay".to_string(), "escape".to_string()),
        ("quick_switcher".to_string(), "ctrl-k".to_string()),
        ("search".to_string(), "ctrl-f".to_string()),
        ("toggle_mute".to_string(), "ctrl-shift-m".to_string()),
        ("toggle_deafen".to_string(), "ctrl-shift-d".to_string()),
        ("toggle_members".to_string(), "ctrl-u".to_string()),
        ("open_settings".to_string(), "ctrl-,".to_string()),
    ])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_server_url")]
    pub server_url: String,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_theme_id")]
    pub theme_id: String,
    #[serde(default)]
    pub compact_mode: bool,
    #[serde(default)]
    pub last_email: String,
    #[serde(default = "default_true")]
    pub game_presence_enabled: bool,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub orangplayer_presence: bool,
    #[serde(default = "default_true")]
    pub orangcalc_popup: bool,
    #[serde(default = "default_true")]
    pub instadownload_popup: bool,
    #[serde(default = "default_true")]
    pub orangmove_popup: bool,
    #[serde(default = "default_true")]
    pub orangmate_embeds: bool,
    #[serde(default)]
    pub developer_mode: bool,
    #[serde(default)]
    pub reduced_motion: bool,

    // accessibility
    #[serde(default = "default_one")]
    pub font_scale: f32,
    #[serde(default = "default_message_density")]
    pub message_density: String,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default)]
    pub underline_links: bool,
    #[serde(default = "default_true")]
    pub send_on_enter: bool,

    #[serde(default)]
    pub audio_input_device: Option<String>,
    #[serde(default)]
    pub audio_output_device: Option<String>,
    #[serde(default)]
    pub camera_device: Option<String>,
    #[serde(default = "default_one")]
    pub input_volume: f32,
    #[serde(default = "default_one")]
    pub output_volume: f32,
    #[serde(default)]
    pub join_muted: bool,
    #[serde(default)]
    pub join_with_video: bool,
    #[serde(default = "default_true")]
    pub noise_suppression: bool,
    #[serde(default)]
    pub push_to_talk: bool,
    #[serde(default = "default_ptt_key")]
    pub push_to_talk_key: String,

    // keybinds
    #[serde(default = "default_keybinds")]
    pub keybinds: HashMap<String, String>,

    // per-server notification preferences
    #[serde(default)]
    pub server_notifications: HashMap<String, ServerNotificationPref>,
}

fn default_server_url() -> String {
    DEFAULT_SERVER_URL.to_string()
}

fn default_theme_id() -> String {
    "dark".to_string()
}

fn default_true() -> bool {
    true
}

fn default_one() -> f32 {
    1.0
}

fn default_message_density() -> String {
    "cozy".to_string()
}

fn default_ptt_key() -> String {
    "v".to_string()
}

fn default_notification_level() -> String {
    "all".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server_url: default_server_url(),
            theme: ThemeMode::Dark,
            theme_id: default_theme_id(),
            compact_mode: false,
            last_email: String::new(),
            game_presence_enabled: true,
            notifications_enabled: true,
            autostart: false,
            orangplayer_presence: true,
            orangcalc_popup: true,
            instadownload_popup: true,
            orangmove_popup: true,
            orangmate_embeds: true,
            developer_mode: false,
            reduced_motion: false,
            font_scale: 1.0,
            message_density: default_message_density(),
            high_contrast: false,
            underline_links: false,
            send_on_enter: true,
            audio_input_device: None,
            audio_output_device: None,
            camera_device: None,
            input_volume: 1.0,
            output_volume: 1.0,
            join_muted: false,
            join_with_video: false,
            noise_suppression: true,
            push_to_talk: false,
            push_to_talk_key: default_ptt_key(),
            keybinds: default_keybinds(),
            server_notifications: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StoredSession {
    pub access_token: Option<String>,
    #[serde(default)]
    pub cookies: Vec<String>,
}

pub fn config_dir() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("lt", "oranges", "orangchat-desktop") {
        let path = dirs.config_dir().to_path_buf();
        let _ = fs::create_dir_all(&path);
        return path;
    }
    let fallback = PathBuf::from(".orangchat-desktop");
    let _ = fs::create_dir_all(&fallback);
    fallback
}

pub fn plugins_dir() -> PathBuf {
    let path = config_dir().join("plugins");
    let _ = fs::create_dir_all(&path);
    path
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_dir().join("config.json");
        let mut cfg = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).ok())
            .unwrap_or_default();
        if let Ok(env_url) = std::env::var("ORANGCHAT_SERVER_URL") {
            let trimmed = env_url.trim().trim_end_matches('/');
            if !trimmed.is_empty() {
                cfg.server_url = trimmed.to_string();
            }
        }
        cfg.server_url = cfg.server_url.trim_end_matches('/').to_string();
        for (k, v) in default_keybinds() {
            cfg.keybinds.entry(k).or_insert(v);
        }
        if !cfg.font_scale.is_finite() {
            cfg.font_scale = 1.0;
        } else {
            cfg.font_scale = cfg.font_scale.clamp(0.75, 1.5);
        }
        if !cfg.input_volume.is_finite() {
            cfg.input_volume = 1.0;
        } else {
            cfg.input_volume = cfg.input_volume.clamp(0.0, 2.0);
        }
        if !cfg.output_volume.is_finite() {
            cfg.output_volume = 1.0;
        } else {
            cfg.output_volume = cfg.output_volume.clamp(0.0, 2.0);
        }
        if cfg.message_density != "cozy" && cfg.message_density != "compact" {
            cfg.message_density = if cfg.compact_mode {
                "compact".to_string()
            } else {
                "cozy".to_string()
            };
        }
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_dir().join("config.json");
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }
}

impl StoredSession {
    pub fn load() -> Self {
        let path = config_dir().join("session.json");
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<StoredSession>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_dir().join("session.json");
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&path)?;
            file.write_all(json.as_bytes())?;
            Ok(())
        }
        #[cfg(not(unix))]
        {
            fs::write(path, json)
        }
    }

    pub fn clear() {
        let path = config_dir().join("session.json");
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_deserializes_with_defaults() {
        let legacy = r#"{"server_url":"https://chat.oranges.lt","theme_id":"obsidian","compact_mode":true}"#;
        let cfg: AppConfig = serde_json::from_str(legacy).expect("legacy config should parse");
        assert_eq!(cfg.theme_id, "obsidian");
        assert!(cfg.compact_mode);
        assert_eq!(cfg.font_scale, 1.0);
        assert_eq!(cfg.message_density, "cozy");
        assert!(cfg.send_on_enter);
        assert!(cfg.noise_suppression);
        assert_eq!(cfg.input_volume, 1.0);
        assert_eq!(cfg.output_volume, 1.0);
        assert_eq!(cfg.push_to_talk_key, "v");
        assert_eq!(cfg.keybinds.get("quick_switcher").map(String::as_str), Some("ctrl-k"));
        assert_eq!(cfg.keybinds.get("close_overlay").map(String::as_str), Some("escape"));
        assert!(cfg.server_notifications.is_empty());
    }
}