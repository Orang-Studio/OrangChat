use std::time::Duration;
pub const ORANGPLAYER_BUS: &str = "org.mpris.MediaPlayer2.orangplayer";
const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: Option<String>,
    pub url: Option<String>,
    pub length_ms: Option<u64>,
    pub position_ms: Option<u64>,
    pub app_name: String,
}

pub fn normalize_media_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return Some(trimmed.to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("spotify:") {
        let parts: Vec<&str> = rest.split(':').filter(|s| !s.is_empty()).collect();
        match parts.as_slice() {
            [kind, id] if matches!(*kind, "track" | "album" | "artist" | "playlist" | "episode" | "show") => {
                return Some(format!("https://open.spotify.com/{kind}/{id}"));
            }
            ["user", _user, "playlist", id] => {
                return Some(format!("https://open.spotify.com/playlist/{id}"));
            }
            _ => {}
        }
    }
    None
}

impl MediaTrack {
    pub fn identity_key(&self) -> (String, String, String, String) {
        (
            self.app_name.clone(),
            self.title.clone(),
            self.artist.clone(),
            self.album.clone(),
        )
    }
}

pub async fn detect_playing_track() -> Option<MediaTrack> {
    #[cfg(target_os = "linux")]
    {
        match tokio::time::timeout(
            Duration::from_secs(3),
            tokio::task::spawn_blocking(detect_playing_track_linux_sync),
        )
        .await
        {
            Ok(Ok(track)) => track,
            _ => None,
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(target_os = "linux")]
fn detect_playing_track_linux_sync() -> Option<MediaTrack> {
    if let Some(track) = query_mpris_bus(ORANGPLAYER_BUS) {
        return Some(track);
    }
    for bus in list_mpris_buses() {
        if bus == ORANGPLAYER_BUS || bus.starts_with("org.mpris.MediaPlayer2.orangplayer.") {
            if let Some(track) = query_mpris_bus(&bus) {
                return Some(track);
            }
        }
    }
    for bus in list_mpris_buses() {
        if bus == ORANGPLAYER_BUS || bus.starts_with("org.mpris.MediaPlayer2.orangplayer.") {
            continue;
        }
        if let Some(track) = query_mpris_bus(&bus) {
            return Some(track);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn list_mpris_buses() -> Vec<String> {
    use std::process::Command;
    if let Ok(out) = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            "--reply-timeout=1000",
            "--dest=org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.ListNames",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return parse_dbus_list_names(&text);
        }
    }
    if let Ok(out) = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout=1",
            "--dest=org.freedesktop.DBus",
            "--object-path=/org/freedesktop/DBus",
            "--method=org.freedesktop.DBus.ListNames",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return parse_gdbus_list_names(&text);
        }
    }
    Vec::new()
}

#[cfg(target_os = "linux")]
fn query_mpris_bus(bus: &str) -> Option<MediaTrack> {
    use std::process::Command;
    let app_name = format_player_name(bus);
    if let Ok(out) = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            "--reply-timeout=1000",
            &format!("--dest={bus}"),
            "/org/mpris/MediaPlayer2",
            "org.freedesktop.DBus.Properties.GetAll",
            "string:org.mpris.MediaPlayer2.Player",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return parse_dbus_get_all_reply(&text, &app_name);
        }
        return None;
    }
    if let Ok(out) = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout=1",
            &format!("--dest={bus}"),
            "--object-path=/org/mpris/MediaPlayer2",
            "--method=org.freedesktop.DBus.Properties.GetAll",
            "org.mpris.MediaPlayer2.Player",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return parse_gdbus_get_all_reply(&text, &app_name);
        }
    }
    None
}

pub fn format_player_name(bus_name: &str) -> String {
    let suffix = bus_name
        .strip_prefix(MPRIS_PREFIX)
        .unwrap_or(bus_name);
    let base = suffix.split(".instance").next().unwrap_or(suffix);
    match base.to_ascii_lowercase().as_str() {
        "orangplayer" => "OrangPlayer".into(),
        "spotify" => "Spotify".into(),
        "vlc" => "VLC".into(),
        "mpv" => "mpv".into(),
        "firefox" => "Firefox".into(),
        "chromium" => "Chromium".into(),
        "chrome" => "Chrome".into(),
        "rhythmbox" => "Rhythmbox".into(),
        "strawberry" => "Strawberry".into(),
        "clementine" => "Clementine".into(),
        "elisa" => "Elisa".into(),
        "amberol" => "Amberol".into(),
        "audacious" => "Audacious".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => "Media Player".into(),
            }
        }
    }
}

pub fn parse_dbus_list_names(raw: &str) -> Vec<String> {
    let mut buses = Vec::new();
    for line in raw.lines() {
        if let Some(val) = extract_quoted_after(line, "string ") {
            if val.starts_with(MPRIS_PREFIX) {
                buses.push(val);
            }
        }
    }
    buses
}

pub fn parse_gdbus_list_names(raw: &str) -> Vec<String> {
    let mut buses = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find('\'') {
        rest = &rest[start + 1..];
        if let Some(end) = rest.find('\'') {
            let item = &rest[..end];
            if item.starts_with(MPRIS_PREFIX) {
                buses.push(item.to_string());
            }
            rest = &rest[end + 1..];
        } else {
            break;
        }
    }
    buses
}

pub fn parse_dbus_get_all_reply(raw: &str, app_name: &str) -> Option<MediaTrack> {
    let lines: Vec<&str> = raw.lines().collect();
    let mut playback_status: Option<String> = None;
    let mut title: Option<String> = None;
    let mut artists: Vec<String> = Vec::new();
    let mut album: Option<String> = None;
    let mut art_url: Option<String> = None;
    let mut url: Option<String> = None;
    let mut length_ms: Option<u64> = None;
    let mut position_ms: Option<u64> = None;

    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(key) = extract_quoted_after(trimmed, "string ") {
            match key.as_str() {
                "PlaybackStatus" => {
                    if let Some(val) = find_next_string(&lines, i + 1, 3) {
                        playback_status = Some(val);
                    }
                }
                "Position" => {
                    if let Some(us) = find_next_int(&lines, i + 1, 3) {
                        if us >= 0 {
                            position_ms = Some((us as u64) / 1000);
                        }
                    }
                }
                "xesam:title" => {
                    if let Some(val) = find_next_string(&lines, i + 1, 3) {
                        title = Some(val);
                    }
                }
                "xesam:album" => {
                    if let Some(val) = find_next_string(&lines, i + 1, 3) {
                        album = Some(val);
                    }
                }
                "mpris:artUrl" => {
                    if let Some(val) = find_next_string(&lines, i + 1, 3) {
                        if !val.trim().is_empty() {
                            art_url = Some(val);
                        }
                    }
                }
                "xesam:url" => {
                    if let Some(val) = find_next_string(&lines, i + 1, 3) {
                        if let Some(norm) = normalize_media_url(&val) {
                            url = Some(norm);
                        }
                    }
                }
                "mpris:length" => {
                    if let Some(us) = find_next_int(&lines, i + 1, 3) {
                        if us > 0 {
                            length_ms = Some((us as u64) / 1000);
                        }
                    }
                }
                "xesam:artist" => {
                    let mut j = i + 1;
                    let mut in_array = false;
                    while j < lines.len() && j < i + 20 {
                        let t = lines[j].trim();
                        if t.contains("array [") {
                            in_array = true;
                        } else if in_array {
                            if t == "]" {
                                break;
                            }
                            if let Some(a) = extract_quoted_after(t, "string ") {
                                let clean = a.trim().to_string();
                                if !clean.is_empty() {
                                    artists.push(clean);
                                }
                            }
                        } else if let Some(a) = extract_quoted_after(t, "string ") {
                            let clean = a.trim().to_string();
                            if !clean.is_empty() {
                                artists.push(clean);
                            }
                            break;
                        }
                        j += 1;
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }

    if playback_status.as_deref() != Some("Playing") {
        return None;
    }
    let title = title?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    Some(MediaTrack {
        title,
        artist: artists.join(", "),
        album: album.unwrap_or_default().trim().to_string(),
        art_url,
        url,
        length_ms,
        position_ms,
        app_name: app_name.to_string(),
    })
}

pub fn parse_gdbus_get_all_reply(raw: &str, app_name: &str) -> Option<MediaTrack> {
    if !raw.contains("'PlaybackStatus': <'Playing'>") {
        return None;
    }
    let title = extract_gdbus_string_field(raw, "'xesam:title':")?;
    if title.trim().is_empty() {
        return None;
    }
    let artist = extract_gdbus_artist(raw).unwrap_or_default();
    let album = extract_gdbus_string_field(raw, "'xesam:album':").unwrap_or_default();
    let art_url = extract_gdbus_string_field(raw, "'mpris:artUrl':").filter(|s| !s.is_empty());
    let url = extract_gdbus_string_field(raw, "'xesam:url':")
        .and_then(|s| normalize_media_url(&s));
    let length_ms = extract_gdbus_int_field(raw, "'mpris:length':")
        .filter(|&v| v > 0)
        .map(|v| (v as u64) / 1000);
    let position_ms = extract_gdbus_int_field(raw, "'Position':")
        .filter(|&v| v >= 0)
        .map(|v| (v as u64) / 1000);
    Some(MediaTrack {
        title: title.trim().to_string(),
        artist,
        album: album.trim().to_string(),
        art_url,
        url,
        length_ms,
        position_ms,
        app_name: app_name.to_string(),
    })
}

fn find_next_string(lines: &[&str], start: usize, max_lookahead: usize) -> Option<String> {
    for line in lines.iter().skip(start).take(max_lookahead) {
        if let Some(val) = extract_quoted_after(line.trim(), "string ") {
            return Some(val);
        }
    }
    None
}

fn find_next_int(lines: &[&str], start: usize, max_lookahead: usize) -> Option<i64> {
    for line in lines.iter().skip(start).take(max_lookahead) {
        let t = line.trim();
        for prefix in ["int64 ", "uint64 ", "int32 ", "uint32 "] {
            if let Some(idx) = t.find(prefix) {
                let num = t[idx + prefix.len()..]
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();
                if let Ok(v) = num.parse::<i64>() {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn extract_quoted_after(line: &str, marker: &str) -> Option<String> {
    let idx = line.find(marker)?;
    let rest = line[idx + marker.len()..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(esc) = chars.next() {
                    match esc {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        other => out.push(other),
                    }
                }
            }
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}

fn extract_gdbus_string_field(raw: &str, key: &str) -> Option<String> {
    let idx = raw.find(key)?;
    let rest = &raw[idx + key.len()..];
    let open = rest.find('<')?;
    let after = rest[open + 1..].trim_start();
    let quote = after.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                out.push(esc);
            }
        } else if c == quote {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn extract_gdbus_artist(raw: &str) -> Option<String> {
    let idx = raw.find("'xesam:artist':")?;
    let rest = &raw[idx + "'xesam:artist':".len()..];
    let start = rest.find('[')?;
    let end = rest[start..].find(']')?;
    let inside = &rest[start + 1..start + end];
    let mut items = Vec::new();
    let mut cur = inside;
    while let Some(q) = cur.find('\'') {
        cur = &cur[q + 1..];
        if let Some(e) = cur.find('\'') {
            let s = cur[..e].trim();
            if !s.is_empty() {
                items.push(s.to_string());
            }
            cur = &cur[e + 1..];
        } else {
            break;
        }
    }
    if items.is_empty() {
        None
    } else {
        Some(items.join(", "))
    }
}

fn extract_gdbus_int_field(raw: &str, key: &str) -> Option<i64> {
    let idx = raw.find(key)?;
    let rest = &raw[idx + key.len()..];
    let open = rest.find('<')?;
    let close = rest[open..].find('>')?;
    let inner = rest[open + 1..open + close].trim();
    inner
        .split_whitespace()
        .last()
        .and_then(|s| s.parse::<i64>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dbus_send_orangplayer_playing() {
        let sample = r#"
method return time=1700000000.1 sender=:1.42 -> destination=:1.99 serial=10 reply_serial=2
   array [
      dict entry(
         string "PlaybackStatus"
         variant             string "Playing"
      )
      dict entry(
         string "Position"
         variant             int64 45000000
      )
      dict entry(
         string "Metadata"
         variant             array [
            dict entry(
               string "xesam:title"
               variant                   string "Midnight Peel"
            )
            dict entry(
               string "xesam:artist"
               variant                   array [
                  string "Citrus Syndicate"
                  string "DJ Zest"
               ]
            )
            dict entry(
               string "xesam:album"
               variant                   string "Obsidian"
            )
            dict entry(
               string "mpris:artUrl"
               variant                   string "https://cdn.oranges.lt/cover.jpg"
            )
            dict entry(
               string "xesam:url"
               variant                   string "https://player.oranges.lt/track/42"
            )
            dict entry(
               string "mpris:length"
               variant                   int64 210000000
            )
         ]
      )
   ]
"#;
        let track = parse_dbus_get_all_reply(sample, "OrangPlayer").unwrap();
        assert_eq!(track.title, "Midnight Peel");
        assert_eq!(track.artist, "Citrus Syndicate, DJ Zest");
        assert_eq!(track.album, "Obsidian");
        assert_eq!(
            track.art_url.as_deref(),
            Some("https://cdn.oranges.lt/cover.jpg")
        );
        assert_eq!(
            track.url.as_deref(),
            Some("https://player.oranges.lt/track/42")
        );
        assert_eq!(track.length_ms, Some(210_000));
        assert_eq!(track.position_ms, Some(45_000));
        assert_eq!(track.app_name, "OrangPlayer");
    }

    #[test]
    fn ignores_paused_dbus_reply() {
        let sample = r#"
      dict entry(
         string "PlaybackStatus"
         variant             string "Paused"
      )
      dict entry(
         string "xesam:title"
         variant             string "Paused Song"
      )
"#;
        assert!(parse_dbus_get_all_reply(sample, "OrangPlayer").is_none());
    }

    #[test]
    fn parses_gdbus_reply_and_player_names() {
        let sample = r#"({'PlaybackStatus': <'Playing'>, 'Position': <int64 12000000>, 'Metadata': <{'xesam:title': <'Track One'>, 'xesam:artist': <['Artist A']>, 'xesam:album': <'Album X'>, 'mpris:length': <int64 180000000>, 'mpris:artUrl': <'https://example.com/a.png'>, 'xesam:url': <'spotify:track:4uLU6hMCjMI75M1A2tKUQC'>}>},)"#;
        let track = parse_gdbus_get_all_reply(sample, "OrangPlayer").unwrap();
        assert_eq!(track.title, "Track One");
        assert_eq!(track.artist, "Artist A");
        assert_eq!(track.album, "Album X");
        assert_eq!(
            track.url.as_deref(),
            Some("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC")
        );
        assert_eq!(track.length_ms, Some(180_000));
        assert_eq!(track.position_ms, Some(12_000));
        assert_eq!(format_player_name(ORANGPLAYER_BUS), "OrangPlayer");
        assert_eq!(
            format_player_name("org.mpris.MediaPlayer2.spotify.instance123"),
            "Spotify"
        );
        assert_eq!(normalize_media_url("file:///home/user/song.mp3"), None);
    }
}