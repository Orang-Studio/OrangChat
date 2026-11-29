use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use chrono::Utc;
use serde::{Deserialize, Serialize};
pub const MAX_PLUGIN_BYTES: u64 = 10 * 1024 * 1024;
pub const ALLOWED_EXTENSIONS: &[&str] = &["js", "mjs", "css", "json", "zip", "ocplugin"];
static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledPlugin {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub kind: String,
    pub size_bytes: u64,
    pub enabled: bool,
    pub installed_at: String,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / MB)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

fn kind_for_extension(ext_lower: &str) -> Option<&'static str> {
    match ext_lower {
        "css" => Some("css"),
        "js" | "mjs" => Some("js"),
        "json" => Some("json"),
        "zip" | "ocplugin" => Some("bundle"),
        _ => None,
    }
}

fn sanitize_filename(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err("Invalid plugin filename.".into());
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.').trim().to_string();
    if cleaned.is_empty() {
        return Err("Invalid plugin filename.".into());
    }
    Ok(cleaned)
}

fn generate_plugin_id() -> String {
    let millis = Utc::now().timestamp_millis().max(0) as u64;
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("plg-{millis:x}-{seq:x}")
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

fn stored_file_path(dir: &Path, plugin: &InstalledPlugin) -> PathBuf {
    dir.join(format!("{}-{}", plugin.id, plugin.filename))
}

fn save_index(dir: &Path, plugins: &[InstalledPlugin]) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create plugins directory: {e}"))?;
    let json = serde_json::to_string_pretty(plugins)
        .map_err(|e| format!("Failed to serialize plugin index: {e}"))?;
    fs::write(index_path(dir), json)
        .map_err(|e| format!("Failed to write plugin index: {e}"))
}

pub fn list_plugins() -> Vec<InstalledPlugin> {
    list_plugins_in(&crate::config::plugins_dir())
}

pub(crate) fn list_plugins_in(dir: &Path) -> Vec<InstalledPlugin> {
    fs::read_to_string(index_path(dir))
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<InstalledPlugin>>(&raw).ok())
        .unwrap_or_default()
}

pub fn install_local_plugin(source_path: &Path) -> Result<InstalledPlugin, String> {
    install_local_plugin_in(&crate::config::plugins_dir(), source_path)
}

pub(crate) fn install_local_plugin_in(
    plugins_dir: &Path,
    source_path: &Path,
) -> Result<InstalledPlugin, String> {
    if source_path.as_os_str().is_empty() {
        return Err("Please enter or browse for a plugin file path.".into());
    }

    let sym_meta = fs::symlink_metadata(source_path)
        .map_err(|e| format!("Cannot access plugin file ({}): {e}", source_path.display()))?;
    if sym_meta.file_type().is_symlink() {
        return Err("Symlinks are not allowed for local plugins.".into());
    }
    if !sym_meta.file_type().is_file() {
        return Err("Plugin path must point to a regular file (directories are not allowed).".into());
    }

    let initial_size = sym_meta.len();
    if initial_size > MAX_PLUGIN_BYTES {
        return Err(format!(
            "Plugin exceeds 10 MB limit ({} > 10 MB).",
            format_bytes(initial_size)
        ));
    }

    let raw_filename = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Plugin filename must be valid UTF-8.".to_string())?;
    let filename = sanitize_filename(raw_filename)?;

    let ext_lower = Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let kind = kind_for_extension(&ext_lower).ok_or_else(|| {
        format!(
            "Unsupported plugin file extension '.{ext_lower}'. Allowed: {}",
            ALLOWED_EXTENSIONS
                .iter()
                .map(|e| format!(".{e}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    })?;

    let name = Path::new(&filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&filename)
        .to_string();

    let src_file = File::open(source_path)
        .map_err(|e| format!("Failed to open plugin file: {e}"))?;
    let open_meta = src_file
        .metadata()
        .map_err(|e| format!("Failed to inspect plugin file: {e}"))?;
    if !open_meta.is_file() {
        return Err("Plugin path must point to a regular file.".into());
    }
    if open_meta.len() > MAX_PLUGIN_BYTES {
        return Err(format!(
            "Plugin exceeds 10 MB limit ({} > 10 MB).",
            format_bytes(open_meta.len())
        ));
    }

    fs::create_dir_all(plugins_dir)
        .map_err(|e| format!("Failed to create plugins directory: {e}"))?;

    let id = generate_plugin_id();
    let plugin_stub = InstalledPlugin {
        id,
        name,
        filename,
        kind: kind.to_string(),
        size_bytes: open_meta.len(),
        enabled: true,
        installed_at: Utc::now().to_rfc3339(),
    };
    let dest_path = stored_file_path(plugins_dir, &plugin_stub);

    let mut dest_file = File::create(&dest_path)
        .map_err(|e| format!("Failed to create destination plugin file: {e}"))?;

    let mut limited = src_file.take(MAX_PLUGIN_BYTES + 1);
    let copied = io::copy(&mut limited, &mut dest_file).map_err(|e| {
        let _ = fs::remove_file(&dest_path);
        format!("Failed to copy plugin file: {e}")
    })?;

    if copied > MAX_PLUGIN_BYTES {
        let _ = fs::remove_file(&dest_path);
        return Err(format!(
            "Plugin exceeds 10 MB limit ({} > 10 MB).",
            format_bytes(copied)
        ));
    }

    let mut installed = plugin_stub;
    installed.size_bytes = copied;

    let mut index = list_plugins_in(plugins_dir);
    index.push(installed.clone());
    if let Err(err) = save_index(plugins_dir, &index) {
        let _ = fs::remove_file(&dest_path);
        return Err(err);
    }

    Ok(installed)
}

pub fn toggle_plugin(id: &str) -> Result<InstalledPlugin, String> {
    toggle_plugin_in(&crate::config::plugins_dir(), id)
}

pub(crate) fn toggle_plugin_in(plugins_dir: &Path, id: &str) -> Result<InstalledPlugin, String> {
    let mut index = list_plugins_in(plugins_dir);
    let plugin = index
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("Plugin '{id}' not found."))?;
    plugin.enabled = !plugin.enabled;
    let updated = plugin.clone();
    save_index(plugins_dir, &index)?;
    Ok(updated)
}

pub fn remove_plugin(id: &str) -> Result<(), String> {
    remove_plugin_in(&crate::config::plugins_dir(), id)
}

pub(crate) fn remove_plugin_in(plugins_dir: &Path, id: &str) -> Result<(), String> {
    let mut index = list_plugins_in(plugins_dir);
    let pos = index
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(|| format!("Plugin '{id}' not found."))?;
    let removed = index.remove(pos);

    let file_path = stored_file_path(plugins_dir, &removed);
    if let Err(err) = fs::remove_file(&file_path) {
        if err.kind() != io::ErrorKind::NotFound {
            return Err(format!("Failed to remove plugin file: {err}"));
        }
    }

    save_index(plugins_dir, &index)
}

pub fn pick_plugin_file() -> Result<Option<PathBuf>, String> {
    #[cfg(target_os = "linux")]
    {
        pick_plugin_file_linux()
    }
    #[cfg(target_os = "windows")]
    {
        pick_plugin_file_windows()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err("Native file picker is not supported on this OS; type or paste the plugin path.".into())
    }
}

#[cfg(target_os = "linux")]
fn pick_plugin_file_linux() -> Result<Option<PathBuf>, String> {
    use std::process::Command;

    let zenity = Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Select Local Plugin (max 10 MB)",
            "--file-filter=OrangChat Plugins | *.js *.mjs *.css *.json *.zip *.ocplugin",
            "--file-filter=All files | *",
        ])
        .output();

    match zenity {
        Ok(out) => {
            if out.status.success() {
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok((!path.is_empty()).then(|| PathBuf::from(path)));
            }
            return Ok(None);
        }
        Err(err) if err.kind() != io::ErrorKind::NotFound => {
            return Err(format!("Failed to launch zenity: {err}"));
        }
        Err(_) => {}
    }

    let kdialog = Command::new("kdialog")
        .args([
            "--getopenfilename",
            ".",
            "OrangChat Plugins (*.js *.mjs *.css *.json *.zip *.ocplugin);;All files (*)",
        ])
        .output();

    match kdialog {
        Ok(out) => {
            if out.status.success() {
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok((!path.is_empty()).then(|| PathBuf::from(path)));
            }
            Ok(None)
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            Err("No native file picker (zenity or kdialog) found; enter the plugin file path manually.".into())
        }
        Err(err) => Err(format!("Failed to launch kdialog: {err}")),
    }
}

#[cfg(target_os = "windows")]
fn pick_plugin_file_windows() -> Result<Option<PathBuf>, String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let filter: Vec<u16> =
        "OrangChat Plugins (*.js;*.mjs;*.css;*.json;*.zip;*.ocplugin)\0*.js;*.mjs;*.css;*.json;*.zip;*.ocplugin\0All Files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
    let title: Vec<u16> = "Select Local Plugin (max 10 MB)\0".encode_utf16().collect();
    let mut file_buf = vec![0u16; 4096];

    unsafe {
        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: GetForegroundWindow(),
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };

        if GetOpenFileNameW(&mut ofn).as_bool() {
            let len = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let selected = String::from_utf16_lossy(&file_buf[..len]);
            if selected.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(PathBuf::from(selected)))
            }
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = format!(
                "orangchat-plugins-test-{label}-{}-{}",
                std::process::id(),
                ID_COUNTER.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(unique);
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn install_list_toggle_and_remove_plugin() {
        let tmp = TempDir::new("lifecycle");
        let plugins_dir = tmp.path.join("plugins");
        let src_css = tmp.path.join("sunset-theme.css");
        fs::write(&src_css, b"body { color: orange; }\n").unwrap();

        let installed = install_local_plugin_in(&plugins_dir, &src_css).expect("install css");
        assert_eq!(installed.name, "sunset-theme");
        assert_eq!(installed.filename, "sunset-theme.css");
        assert_eq!(installed.kind, "css");
        assert_eq!(installed.size_bytes, 24);
        assert!(installed.enabled);

        let stored = stored_file_path(&plugins_dir, &installed);
        assert!(stored.is_file(), "copied plugin file should exist");

        let listed = list_plugins_in(&plugins_dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0], installed);

        let disabled = toggle_plugin_in(&plugins_dir, &installed.id).expect("disable plugin");
        assert!(!disabled.enabled);
        assert!(!list_plugins_in(&plugins_dir)[0].enabled);

        let reenabled = toggle_plugin_in(&plugins_dir, &installed.id).expect("re-enable plugin");
        assert!(reenabled.enabled);

        remove_plugin_in(&plugins_dir, &installed.id).expect("remove plugin");
        assert!(list_plugins_in(&plugins_dir).is_empty());
        assert!(!stored.exists(), "copied plugin file should be deleted");
    }

    #[test]
    fn rejects_plugin_exceeding_10mb_limit() {
        let tmp = TempDir::new("oversize");
        let plugins_dir = tmp.path.join("plugins");
        let huge = tmp.path.join("too-big.js");
        let f = File::create(&huge).unwrap();
        f.set_len(MAX_PLUGIN_BYTES + 1).unwrap();
        drop(f);

        let err = install_local_plugin_in(&plugins_dir, &huge).unwrap_err();
        assert!(
            err.contains("10 MB"),
            "error should mention 10 MB limit, got: {err}"
        );
        assert!(list_plugins_in(&plugins_dir).is_empty());
    }

    #[test]
    fn rejects_disallowed_extensions() {
        let tmp = TempDir::new("bad-ext");
        let plugins_dir = tmp.path.join("plugins");
        for bad in ["malware.exe", "script.sh", "readme.txt", "noext"] {
            let p = tmp.path.join(bad);
            fs::write(&p, b"hello").unwrap();
            let err = install_local_plugin_in(&plugins_dir, &p).unwrap_err();
            assert!(
                err.contains("Unsupported plugin file extension"),
                "expected extension rejection for {bad}, got: {err}"
            );
        }
        assert!(list_plugins_in(&plugins_dir).is_empty());
    }

    #[test]
    fn rejects_directories_and_symlinks() {
        let tmp = TempDir::new("non-regular");
        let plugins_dir = tmp.path.join("plugins");
        let subdir = tmp.path.join("folder.js");
        fs::create_dir_all(&subdir).unwrap();
        let err = install_local_plugin_in(&plugins_dir, &subdir).unwrap_err();
        assert!(err.contains("regular file"), "got: {err}");

        #[cfg(unix)]
        {
            let target = tmp.path.join("real.js");
            fs::write(&target, b"console.log(1);").unwrap();
            let link = tmp.path.join("link.js");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            let sym_err = install_local_plugin_in(&plugins_dir, &link).unwrap_err();
            assert!(sym_err.contains("Symlinks"), "got: {sym_err}");
        }
    }

    #[test]
    fn formats_byte_sizes_human_readably() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(10 * 1024 * 1024), "10.00 MB");
    }
}