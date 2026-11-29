#![allow(dead_code)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};
use serde::Deserialize;
pub mod game_presence;
pub mod media_presence;
pub mod orangtask;
static MEDIA_PRESENCE_ENABLED: AtomicBool = AtomicBool::new(true);
static CURRENT_MEDIA_TRACK: OnceLock<RwLock<Option<media_presence::MediaTrack>>> = OnceLock::new();

pub fn is_media_presence_enabled() -> bool {MEDIA_PRESENCE_ENABLED.load(Ordering::Relaxed)}
pub fn set_media_presence_enabled(enabled: bool) {
    MEDIA_PRESENCE_ENABLED.store(enabled, Ordering::Relaxed);
    if !enabled {
        set_current_media_track(None);
    }
}

pub fn current_media_track() -> Option<media_presence::MediaTrack> {
    CURRENT_MEDIA_TRACK
        .get_or_init(|| RwLock::new(None))
        .read()
        .ok()
        .and_then(|g| g.clone())
}

pub fn set_current_media_track(track: Option<media_presence::MediaTrack>) {
    if let Ok(mut g) = CURRENT_MEDIA_TRACK.get_or_init(|| RwLock::new(None)).write() {
        *g = track;
    }
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    let url = url::Url::parse(url.trim()).map_err(|_| "Invalid URL".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("Only http:// and https:// URLs can be opened".into());
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url.as_str())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

        let target = HSTRING::from(url.as_str());
        let result = unsafe {
            ShellExecuteW(None, w!("open"), &target, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        };
        let code = result.0 as isize;
        if code <= 32 {
            return Err(format!("Failed to open browser (Windows error {code})"));
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url.as_str())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        Err("Opening URLs is unsupported on this OS".into())
    }
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub severity: String,
    pub latest: Option<String>,
    pub min_supported: Option<String>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdatePolicyResponse {
    #[serde(default)]
    severity: String,
    #[serde(default)]
    latest: Option<String>,
    #[serde(default)]
    min_supported: Option<String>,
}

pub fn show_notification(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();

    #[cfg(target_os = "linux")]
    {
        std::thread::spawn(move || {
            if let Err(err) = notify_rust::Notification::new()
                .appname("OrangChat")
                .summary(&title)
                .body(&body)
                .timeout(notify_rust::Timeout::Milliseconds(5000))
                .show()
            {
                tracing::debug!(error = %err, "linux desktop notification failed");
            }
        });
    }

    #[cfg(target_os = "windows")]
    {
        std::thread::spawn(move || {
            show_windows_balloon_notification(&title, &body);
        });
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        tracing::debug!(title, body, "notification not supported on this OS");
    }
}

#[cfg(target_os = "windows")]
fn show_windows_balloon_notification(title: &str, body: &str) {
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_INFO, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    fn copy_wide(dst: &mut [u16], text: &str) {
        if dst.is_empty() {
            return;
        }
        let max = dst.len() - 1;
        for (slot, unit) in dst.iter_mut().take(max).zip(text.encode_utf16()) {
            *slot = unit;
        }
    }

    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: GetForegroundWindow(),
            uID: 0x4F43_0001,
            uFlags: NIF_INFO | NIF_TIP,
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };
        copy_wide(&mut data.szTip, "OrangChat");
        copy_wide(&mut data.szInfoTitle, title);
        copy_wide(&mut data.szInfo, body);

        if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }
}

pub fn set_badge_count(count: u32) {
    #[cfg(target_os = "linux")]
    {
        tracing::debug!(count, "badge count updated (linux)");
    }
    #[cfg(target_os = "windows")]
    {
        tracing::debug!(count, "badge count updated (windows)");
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = count;
    }
}

pub fn flash_window() {
    #[cfg(target_os = "linux")]
    {
        tracing::debug!("flash_window requested (linux)");
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            FlashWindowEx, GetForegroundWindow, FLASHWINFO, FLASHW_ALL, FLASHW_TIMERNOFG,
        };
        unsafe {
            let hwnd = GetForegroundWindow();
            if !hwnd.0.is_null() {
                let info = FLASHWINFO {
                    cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                    hwnd,
                    dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG,
                    uCount: 3,
                    dwTimeout: 0,
                };
                let _ = FlashWindowEx(&info);
            }
        }
    }
}

pub fn init_system_tray() {
    #[cfg(target_os = "linux")]
    {
        tracing::debug!("system tray stub (linux)");
    }
    #[cfg(target_os = "windows")]
    {
        tracing::debug!("system tray stub (windows)");
    }
}

#[cfg(target_os = "linux")]
const LINUX_APP_ICON_SVG: &[u8] = include_bytes!("../../assets/icon.svg");
#[cfg(target_os = "linux")]
const LINUX_APP_ICON_PNG: &[u8] = include_bytes!("../../assets/orangchat.png");

#[cfg(any(target_os = "linux", test))]
fn linux_application_desktop_entry(exe_path: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=OrangChat\n\
         Comment=OrangChat Native Desktop Client\n\
         Exec=\"{exe_path}\"\n\
         Icon=lt.oranges.orangchat\n\
         Terminal=false\n\
         StartupWMClass=lt.oranges.orangchat\n\
         Categories=Network;InstantMessaging;Chat;\n\
         NoDisplay=false\n"
    )
}

#[cfg(target_os = "linux")]
fn linux_data_home() -> Option<std::path::PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return Some(std::path::PathBuf::from(trimmed));
        }
    }
    directories::BaseDirs::new().map(|b| b.data_dir().to_path_buf())
}

#[cfg(target_os = "linux")]
fn write_if_changed(path: &std::path::Path, bytes: &[u8]) -> bool {
    if let Ok(existing) = std::fs::read(path) {
        if existing == bytes {
            return false;
        }
    }
    if let Some(parent) = path.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            tracing::debug!(path = %parent.display(), error = %err, "failed to create linux desktop dir");
            return false;
        }
    }
    if let Err(err) = std::fs::write(path, bytes) {
        tracing::debug!(path = %path.display(), error = %err, "failed to write linux desktop integration file");
        return false;
    }
    true
}

pub fn ensure_linux_desktop_integration() {
    #[cfg(target_os = "linux")]
    {
        let Some(data_home) = linux_data_home() else {
            return;
        };
        let hicolor = data_home.join("icons").join("hicolor");
        let svg_path = hicolor
            .join("scalable")
            .join("apps")
            .join("lt.oranges.orangchat.svg");
        let png_256_path = hicolor
            .join("256x256")
            .join("apps")
            .join("lt.oranges.orangchat.png");
        let png_128_path = hicolor
            .join("128x128")
            .join("apps")
            .join("lt.oranges.orangchat.png");
        let pixmaps_path = data_home
            .join("pixmaps")
            .join("lt.oranges.orangchat.png");

        let mut icons_updated = false;
        icons_updated |= write_if_changed(&svg_path, LINUX_APP_ICON_SVG);
        icons_updated |= write_if_changed(&png_256_path, LINUX_APP_ICON_PNG);
        icons_updated |= write_if_changed(&png_128_path, LINUX_APP_ICON_PNG);
        icons_updated |= write_if_changed(&pixmaps_path, LINUX_APP_ICON_PNG);

        let apps_dir = data_home.join("applications");
        let desktop_path = apps_dir.join("lt.oranges.orangchat.desktop");
        let mut desktop_updated = false;
        if let Ok(exe) = std::env::current_exe() {
            let entry = linux_application_desktop_entry(&exe.to_string_lossy());
            desktop_updated = write_if_changed(&desktop_path, entry.as_bytes());
        }

        if icons_updated || desktop_updated {
            std::thread::spawn(move || {
                if icons_updated {
                    let _ = std::process::Command::new("gtk-update-icon-cache")
                        .args(["-f", "-t"])
                        .arg(&hicolor)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status();
                }
                if desktop_updated {
                    let _ = std::process::Command::new("update-desktop-database")
                        .arg(&apps_dir)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status();
                }
            });
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn linux_autostart_desktop_entry(exe_path: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=OrangChat\n\
         Comment=OrangChat Native Desktop Client\n\
         Exec=\"{exe_path}\"\n\
         Icon=lt.oranges.orangchat\n\
         Terminal=false\n\
         StartupWMClass=lt.oranges.orangchat\n\
         Categories=Network;InstantMessaging;Chat;\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

#[cfg(target_os = "linux")]
fn linux_autostart_file_path() -> Result<std::path::PathBuf, String> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return Ok(std::path::PathBuf::from(trimmed)
                .join("autostart")
                .join("orangchat-desktop.desktop"));
        }
    }
    if let Some(base) = directories::BaseDirs::new() {
        return Ok(base
            .config_dir()
            .join("autostart")
            .join("orangchat-desktop.desktop"));
    }
    Err("Could not determine XDG config directory".into())
}

#[cfg(target_os = "windows")]
const WINDOWS_RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(target_os = "windows")]
const WINDOWS_RUN_VALUE: &str = "OrangChatDesktop";

#[cfg(target_os = "windows")]
fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux_autostart_file_path().is_ok_and(|p| p.exists())
    }
    #[cfg(target_os = "windows")]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
        };
        let subkey = wide_nul(WINDOWS_RUN_SUBKEY);
        let value = wide_nul(WINDOWS_RUN_VALUE);
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_QUERY_VALUE,
                &mut hkey,
            )
            .is_err()
            {
                return false;
            }
            let exists = RegQueryValueExW(
                hkey,
                PCWSTR(value.as_ptr()),
                None,
                None,
                None,
                None,
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            exists
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let path = linux_autostart_file_path()?;
        if enabled {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create autostart dir: {e}"))?;
            }
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
            let content = linux_autostart_desktop_entry(&exe.to_string_lossy());
            std::fs::write(&path, content)
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
            tracing::info!(path = %path.display(), "enabled linux autostart");
        } else if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Failed to remove {}: {e}", path.display()))?;
            tracing::info!(path = %path.display(), "disabled linux autostart");
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
            KEY_SET_VALUE, REG_SZ,
        };

        let subkey = wide_nul(WINDOWS_RUN_SUBKEY);
        let value_name = wide_nul(WINDOWS_RUN_VALUE);
        let mut hkey = HKEY::default();

        unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
            .ok()
            .map_err(|e| format!("Failed to open HKCU Run key: {e}"))?;

            let result = if enabled {
                let exe = std::env::current_exe()
                    .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
                let quoted = format!("\"{}\"", exe.to_string_lossy());
                let wide_data = wide_nul(&quoted);
                let byte_slice = std::slice::from_raw_parts(
                    wide_data.as_ptr() as *const u8,
                    wide_data.len() * std::mem::size_of::<u16>(),
                );
                RegSetValueExW(
                    hkey,
                    PCWSTR(value_name.as_ptr()),
                    Some(0),
                    REG_SZ,
                    Some(byte_slice),
                )
                .ok()
                .map_err(|e| format!("Failed to set HKCU Run value: {e}"))
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
                Ok(())
            };
            let _ = RegCloseKey(hkey);
            result
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = enabled;
        Ok(())
    }
}

pub async fn check_for_updates(server_url: &str) -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let base = server_url.trim_end_matches('/');
    let url = format!("{base}/api/updates/policy?platform=desktop&version={current}");

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .user_agent(format!(
            "OrangChatDesktop/{current} (GPUI; {})",
            std::env::consts::OS
        ))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let res = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("Server returned HTTP {}", res.status()));
    }

    let policy: UpdatePolicyResponse = res
        .json()
        .await
        .map_err(|e| format!("Invalid update policy response: {e}"))?;

    let sev = if policy.severity.is_empty() {
        "none".to_string()
    } else {
        policy.severity.to_lowercase()
    };

    let message = match sev.as_str() {
        "none" => match &policy.latest {
            Some(latest) if !latest.is_empty() => {
                format!("Up to date (v{current}; server latest v{latest})")
            }
            _ => format!("Up to date (v{current})"),
        },
        "required" => format!(
            "Update required! Current v{current}, latest v{}",
            policy.latest.as_deref().unwrap_or("unknown")
        ),
        _ => format!(
            "Update available: v{} (current v{current})",
            policy.latest.as_deref().unwrap_or("unknown")
        ),
    };

    Ok(UpdateCheckResult {
        current_version: current,
        severity: sev,
        latest: policy.latest,
        min_supported: policy.min_supported,
        message,
    })
}

pub fn screen_share_backend() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        "PipeWire / xdg-desktop-portal (planned)"
    }
    #[cfg(target_os = "windows")]
    {
        "Windows Graphics Capture / DXGI (planned)"
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        "Unsupported"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_linux_autostart_desktop_entry() {
        let entry = linux_autostart_desktop_entry("/usr/bin/orangchat-desktop");
        assert!(entry.contains("[Desktop Entry]"));
        assert!(entry.contains("Exec=\"/usr/bin/orangchat-desktop\""));
        assert!(entry.contains("Icon=lt.oranges.orangchat"));
        assert!(entry.contains("StartupWMClass=lt.oranges.orangchat"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));

        let app_entry = linux_application_desktop_entry("/usr/bin/orangchat-desktop");
        assert!(app_entry.contains("Icon=lt.oranges.orangchat"));
        assert!(app_entry.contains("StartupWMClass=lt.oranges.orangchat"));
        assert!(app_entry.contains("NoDisplay=false"));
    }
}