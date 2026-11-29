use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use serde::Deserialize;
const EMBEDDED_GAMES_JSON: &str = include_str!("../../../../packages/shared/games.json");
#[cfg(any(target_os = "linux", test))]
const MAX_ARGS_SCANNED: usize = 64;
const NEVER_A_GAME: &[&str] = &[
    "dolphin",
    "nautilus",
    "thunar",
    "nemo",
    "pcmanfm",
    "pcmanfm-qt",
    "kate",
    "kwrite",
    "konsole",
    "alacritty",
    "kitty",
    "wezterm",
    "gnome-terminal",
    "bash",
    "zsh",
    "fish",
    "sh",
    "conhost.exe",
    "explorer.exe",
    "gameoverlayui",
    "plugplay.exe",
    "pressure-vessel-wrap",
    "pv-bwrap",
    "reaper",
    "rpcss.exe",
    "services.exe",
    "srt-logger",
    "start.exe",
    "steam",
    "steam.exe",
    "steamwebhelper",
    "svchost.exe",
    "tabtip.exe",
    "wine",
    "wine-preloader",
    "wine64",
    "wine64-preloader",
    "winedevice.exe",
    "wineserver",
];

fn is_never_a_game(name: &str) -> bool {
    NEVER_A_GAME.contains(&name)
}

pub fn normalize_process_name(value: &str) -> String {
    let trimmed = value
        .trim()
        .trim_end_matches(" (deleted)")
        .trim()
        .trim_matches('"');
    let basename = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    basename
        .strip_suffix(".app")
        .unwrap_or(&basename)
        .to_string()
}

fn is_plausible_process_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.starts_with('@')
        && !name.contains('(')
        && !name.contains(')')
}

#[cfg(any(target_os = "linux", test))]
fn extract_linux_proc_candidates(comm: &str, cmdline_raw: &[u8], exe: &str) -> Vec<String> {
    let argv: Vec<String> = cmdline_raw
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    if argv.is_empty() {
        return Vec::new();
    }

    let mut raw_names = Vec::with_capacity(4);
    if !comm.trim().is_empty() {
        raw_names.push(comm.to_string());
    }
    raw_names.push(argv[0].clone());
    if !exe.trim().is_empty() {
        raw_names.push(exe.to_string());
    }
    for arg in argv.iter().skip(1).take(MAX_ARGS_SCANNED.saturating_sub(1)) {
        if !arg.starts_with('-') && arg.to_ascii_lowercase().ends_with(".exe") {
            raw_names.push(arg.clone());
        }
    }

    raw_names
        .into_iter()
        .map(|s| normalize_process_name(&s))
        .filter(|name| is_plausible_process_name(name) && !is_never_a_game(name))
        .collect()
}

#[derive(Debug, Deserialize)]
struct GamesRegistryFile {
    games: Vec<GameEntry>,
}

#[derive(Debug, Deserialize)]
struct GameEntry {
    id: String,
    name: String,
    #[serde(default)]
    executables: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedGame {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Default, Clone)]
pub struct GameRegistry {
    by_exe: HashMap<String, DetectedGame>,
}

impl GameRegistry {
    pub fn load_embedded() -> Self {
        Self::parse_json(EMBEDDED_GAMES_JSON).unwrap_or_default()
    }

    #[allow(dead_code)]
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read games.json: {e}"))?;
        Self::parse_json(&raw)
    }

    pub fn parse_json(raw: &str) -> Result<Self, String> {
        let parsed: GamesRegistryFile =
            serde_json::from_str(raw).map_err(|e| format!("parse games.json: {e}"))?;
        let mut by_exe = HashMap::with_capacity(parsed.games.len());
        for g in parsed.games {
            let info = DetectedGame {
                id: g.id.clone(),
                name: g.name,
            };
            for exe in g.executables {
                let key = normalize_process_name(&exe);
                if !key.is_empty() && !is_never_a_game(&key) {
                    by_exe.insert(key, info.clone());
                }
            }
            if g.id.eq_ignore_ascii_case("dolphin") {
                by_exe
                    .entry("dolphin-emu".to_string())
                    .or_insert_with(|| info.clone());
                by_exe
                    .entry("dolphin-emu-qt2".to_string())
                    .or_insert_with(|| info.clone());
            }
        }
        Ok(Self { by_exe })
    }

    pub fn match_process_names(&self, names: &[String]) -> Option<DetectedGame> {
        if self.by_exe.is_empty() {
            return None;
        }
        for proc_name in names {
            let lower = normalize_process_name(proc_name);
            if lower.is_empty() || is_never_a_game(&lower) {
                continue;
            }
            if let Some(found) = self.by_exe.get(&lower) {
                return Some(found.clone());
            }
            if let Some(stem) = lower.strip_suffix(".exe") {
                if !stem.is_empty() && !is_never_a_game(stem) {
                    if let Some(found) = self.by_exe.get(stem) {
                        return Some(found.clone());
                    }
                }
            }
        }
        None
    }

    pub fn detect_running(&self) -> Option<DetectedGame> {
        let procs = list_running_processes();
        self.match_process_names(&procs)
    }
}

#[allow(dead_code)]
pub async fn detect_media_track() -> Option<super::media_presence::MediaTrack> {
    if !super::is_media_presence_enabled() {
        return None;
    }
    super::media_presence::detect_playing_track().await
}

pub fn list_running_processes() -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let mut seen = HashSet::new();
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let fname = entry.file_name();
                if fname
                    .to_str()
                    .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
                {
                    let proc_dir = entry.path();
                    let comm = fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
                    let cmdline = fs::read(proc_dir.join("cmdline")).unwrap_or_default();
                    let exe = fs::read_link(proc_dir.join("exe"))
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    for candidate in extract_linux_proc_candidates(&comm, &cmdline, &exe) {
                        seen.insert(candidate);
                    }
                }
            }
        }
        let mut names: Vec<String> = seen.into_iter().collect();
        names.sort();
        names
    }
    #[cfg(target_os = "windows")]
    {
        let mut seen = HashSet::new();
        for raw in list_running_processes_windows() {
            let norm = normalize_process_name(&raw);
            if is_plausible_process_name(&norm) && !is_never_a_game(&norm) {
                seen.insert(norm);
            }
        }
        let mut names: Vec<String> = seen.into_iter().collect();
        names.sort();
        names
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Vec::new()
    }
}

#[cfg(target_os = "windows")]
fn list_running_processes_windows() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut names = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                if len > 0 {
                    let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if !exe.is_empty() {
                        names.push(exe);
                    }
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn loads_embedded_and_shared_games_registry() {
        let embedded = GameRegistry::load_embedded();
        assert!(!embedded.by_exe.is_empty());

        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/shared/games.json");
        if path.exists() {
            let reg = GameRegistry::load_from_path(&path).expect("games.json should parse");
            assert!(!reg.by_exe.is_empty());
        }
    }

    #[test]
    fn matches_process_names_case_insensitively() {
        let sample = r#"{
            "games": [
                { "id": "cs2", "name": "Counter-Strike 2", "executables": ["cs2.exe", "cs2"] }
            ]
        }"#;
        let reg = GameRegistry::parse_json(sample).unwrap();
        let found = reg.match_process_names(&["bash".into(), "CS2.EXE".into()]);
        assert_eq!(
            found,
            Some(DetectedGame {
                id: "cs2".into(),
                name: "Counter-Strike 2".into(),
            })
        );
        let found_no_ext = reg.match_process_names(&["cs2".into()]);
        assert_eq!(found_no_ext.map(|g| g.id), Some("cs2".into()));
    }

    #[test]
    fn kde_dolphin_never_matches_dolphin_emulator() {
        let sample = r#"{
            "games": [
                { "id": "dolphin", "name": "Dolphin", "executables": ["dolphin.exe"] }
            ]
        }"#;
        let reg = GameRegistry::parse_json(sample).unwrap();
        assert_eq!(reg.match_process_names(&["dolphin".into(), "/usr/bin/dolphin".into()]), None);
        assert_eq!(
            reg.match_process_names(&["dolphin-emu".into()]).map(|g| g.id),
            Some("dolphin".into())
        );
        assert_eq!(
            reg.match_process_names(&["dolphin-emu-qt2".into()]).map(|g| g.id),
            Some("dolphin".into())
        );
        assert_eq!(
            reg.match_process_names(&["Dolphin.exe".into()]).map(|g| g.id),
            Some("dolphin".into())
        );
    }

    #[test]
    fn extracts_wine_proton_exe_from_cmdline_and_filters_wrappers() {
        let cmdline = b"/usr/bin/wine64\0C:\\Games\\Cyberpunk\\Cyberpunk2077.exe\0--fullscreen\0";
        let names = extract_linux_proc_candidates("wine64-preloader", cmdline, "/usr/bin/wine64-preloader");
        assert!(names.contains(&"cyberpunk2077.exe".to_string()));
        assert!(!names.contains(&"wine64".to_string()));
        assert!(!names.contains(&"wine64-preloader".to_string()));
    }
}