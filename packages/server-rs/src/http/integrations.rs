use std::time::Duration;

use axum::extract::State;
use axum::http::header::{ACCEPT, ACCEPT_LANGUAGE, CONTENT_TYPE, LOCATION, USER_AGENT};
use axum::routing::post;
use axum::{Json, Router};
use reqwest::Url;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::http::attachments::store_pending_media;
use crate::http::link_previews::public_client_builder;
use crate::http::AuthUser;
use crate::ids::cuid;
use crate::services::rate_limit;
use crate::state::AppState;

const FETCH_TIMEOUT: Duration = Duration::from_secs(12);
const VIDEO_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_VIDEO_BYTES: usize = 50 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;
const END_CARD_TRIM_SECS: f64 = 1.6;
const MIN_TRIM_DURATION_SECS: f64 = 4.0;
const BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";

pub fn routes() -> Router<AppState> {
    Router::new().route("/integrations/instadownload", post(instadownload))
}

#[derive(Deserialize)]
struct InstaDownloadRequest {
    url: String,
    #[serde(rename = "channelId", default)]
    _channel_id: Option<String>,
}

struct ParsedInstaUrl {
    code: String,
    clean_url: String,
}

fn parse_instagram_url(raw: &str) -> Option<ParsedInstaUrl> {
    let url = Url::parse(raw.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "instagram.com" | "www.instagram.com" | "m.instagram.com" | "instagr.am"
    ) {
        return None;
    }
    let segments: Vec<&str> = url
        .path_segments()?
        .filter(|s| !s.is_empty())
        .collect();
    let pos = segments
        .iter()
        .position(|s| matches!(*s, "reel" | "reels" | "p" | "tv"))?;
    let kind = segments[pos];
    let code = segments.get(pos + 1)?;
    let valid = !code.is_empty()
        && code.len() <= 24
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        return None;
    }
    Some(ParsedInstaUrl {
        code: (*code).to_string(),
        clean_url: format!("https://www.instagram.com/{kind}/{code}/"),
    })
}

fn is_allowed_video_url(url: &Url) -> bool {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    if url.port_or_known_default() != Some(443) {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "cdninstagram.com"
        || host.ends_with(".cdninstagram.com")
        || host == "fbcdn.net"
        || host.ends_with(".fbcdn.net")
        || host == "instagram.com"
        || host.ends_with(".instagram.com")
}

async fn instadownload(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<InstaDownloadRequest>,
) -> AppResult<Json<Value>> {
    rate_limit::check(
        &state,
        "instadownload",
        &user.user_id,
        rate_limit::LINK_PREVIEW_PER_USER,
    )
    .await?;

    let parsed = parse_instagram_url(&body.url)
        .ok_or_else(|| AppError::BadRequest("Provide a valid Instagram post or reel URL".into()))?;

    let video_url = discover_video_url(&parsed.code).await;
    let Some(video_url) = video_url else {
        return Ok(Json(fallback_response(&parsed.clean_url)));
    };

    let Ok(raw_video) = download_video(&video_url).await else {
        return Ok(Json(fallback_response(&parsed.clean_url)));
    };

    let (processed, duration) = process_video_with_ffmpeg(raw_video).await;
    let filename = format!("instagram_{}.mp4", parsed.code);
    let attachment = store_pending_media(
        &state,
        &user.user_id,
        processed,
        &filename,
        "video/mp4",
        duration,
    )
    .await?;

    Ok(Json(json!({
        "ok": true,
        "converted": true,
        "cleanUrl": parsed.clean_url,
        "attachment": attachment,
    })))
}

fn fallback_response(clean_url: &str) -> Value {
    json!({
        "ok": true,
        "converted": false,
        "cleanUrl": clean_url,
        "attachment": null,
        "note": "Tracking removed. Instagram restricted direct video download for this post.",
    })
}

async fn discover_video_url(code: &str) -> Option<Url> {
    if let Some(url) = fetch_embed_video_url(code).await {
        return Some(url);
    }
    fetch_graphql_video_url(code).await
}

async fn fetch_embed_video_url(code: &str) -> Option<Url> {
    let embed_url = Url::parse(&format!(
        "https://www.instagram.com/p/{code}/embed/captioned/"
    ))
    .ok()?;
    let client = public_client_builder(&embed_url).await.ok()?
        .connect_timeout(Duration::from_secs(5))
        .timeout(FETCH_TIMEOUT)
        .build()
        .ok()?;
    let res = client
        .get(embed_url)
        .header(USER_AGENT, BROWSER_UA)
        .header(ACCEPT, "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8")
        .header(ACCEPT_LANGUAGE, "en-US,en;q=0.9")
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let html = res.text().await.ok()?;
    extract_video_url_from_text(&html).and_then(|u| Url::parse(&u).ok())
}

async fn fetch_graphql_video_url(code: &str) -> Option<Url> {
    let gql_url = Url::parse(&format!(
        "https://www.instagram.com/graphql/query/?query_hash=b3055c01b4b222b8a47dc12b090e4e64&variables=%7B%22shortcode%22%3A%22{code}%22%7D"
    ))
    .ok()?;
    let client = public_client_builder(&gql_url).await.ok()?
        .connect_timeout(Duration::from_secs(5))
        .timeout(FETCH_TIMEOUT)
        .build()
        .ok()?;
    let res = client
        .get(gql_url)
        .header(USER_AGENT, BROWSER_UA)
        .header(ACCEPT, "application/json,*/*;q=0.8")
        .header(ACCEPT_LANGUAGE, "en-US,en;q=0.9")
        .header("x-ig-app-id", "936619743392459")
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let text = res.text().await.ok()?;
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        if let Some(u) = v
            .pointer("/data/shortcode_media/video_url")
            .and_then(Value::as_str)
            .and_then(|s| Url::parse(s).ok())
        {
            return Some(u);
        }
    }
    extract_video_url_from_text(&text).and_then(|u| Url::parse(&u).ok())
}

fn extract_video_url_from_text(text: &str) -> Option<String> {
    for (open, close) in [
        ("\\\"video_url\\\":\\\"", "\\\""),
        ("\"video_url\":\"", "\""),
    ] {
        let Some(start) = text.find(open) else {
            continue;
        };
        let rest = &text[start + open.len()..];
        let Some(end) = rest.find(close) else {
            continue;
        };
        let candidate = unescape_json_url(&rest[..end]);
        if candidate.starts_with("https://") {
            return Some(candidate);
        }
    }
    None
}

fn unescape_json_url(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        if chars.peek() != Some(&'u') {
            continue;
        }
        let hex: String = chars.clone().skip(1).take(4).collect();
        if let Some(decoded) = u32::from_str_radix(&hex, 16)
            .ok()
            .and_then(char::from_u32)
        {
            for _ in 0..5 {
                chars.next();
            }
            out.push(decoded);
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
}

async fn download_video(initial_url: &Url) -> Result<Vec<u8>, ()> {
    let mut url = initial_url.clone();
    for redirect_count in 0..=MAX_REDIRECTS {
        if !is_allowed_video_url(&url) {
            return Err(());
        }
        let client = public_client_builder(&url).await.map_err(|_| ())?
            .connect_timeout(Duration::from_secs(5))
            .timeout(VIDEO_TIMEOUT)
            .build()
            .map_err(|_| ())?;
        let mut res = client
            .get(url.clone())
            .header(USER_AGENT, BROWSER_UA)
            .send()
            .await
            .map_err(|_| ())?;
        if res.status().is_redirection() {
            if redirect_count == MAX_REDIRECTS {
                return Err(());
            }
            let loc = res
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(())?;
            url = url.join(loc).map_err(|_| ())?;
            continue;
        }
        if !res.status().is_success() {
            return Err(());
        }
        if let Some(ct) = res.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
            let ct = ct.to_ascii_lowercase();
            if !(ct.starts_with("video/") || ct.starts_with("application/octet-stream")) {
                return Err(());
            }
        }
        if res
            .content_length()
            .is_some_and(|len| len as usize > MAX_VIDEO_BYTES)
        {
            return Err(());
        }
        let mut buf = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|_| ())? {
            if buf.len().saturating_add(chunk.len()) > MAX_VIDEO_BYTES {
                return Err(());
            }
            buf.extend_from_slice(&chunk);
        }
        if buf.len() < 12 {
            return Err(());
        }
        return Ok(buf);
    }
    Err(())
}

async fn probe_duration(path: &std::path::Path) -> Option<f64> {
    let output = tokio::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let secs: f64 = text.trim().parse().ok()?;
    (secs.is_finite() && secs > 0.0).then_some(secs)
}

async fn process_video_with_ffmpeg(raw: Vec<u8>) -> (Vec<u8>, Option<f64>) {
    let token = cuid();
    let dir = std::env::temp_dir();
    let in_path = dir.join(format!("oc_ig_in_{token}.mp4"));
    let out_path = dir.join(format!("oc_ig_out_{token}.mp4"));

    if tokio::fs::write(&in_path, &raw).await.is_err() {
        return (raw, None);
    }

    let duration = probe_duration(&in_path).await;
    let trimmed_duration = duration
        .filter(|d| *d > MIN_TRIM_DURATION_SECS)
        .map(|d| (d - END_CARD_TRIM_SECS).max(0.5));

    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.arg("-y").arg("-v").arg("error").arg("-i").arg(&in_path);
    if let Some(target_secs) = trimmed_duration {
        cmd.arg("-t").arg(format!("{target_secs:.3}"));
    }
    cmd.args(["-c", "copy", "-movflags", "+faststart"])
        .arg(&out_path);

    let result = match cmd.status().await {
        Ok(status) if status.success() => match tokio::fs::read(&out_path).await {
            Ok(processed) if !processed.is_empty() && processed.len() <= MAX_VIDEO_BYTES => {
                let final_dur = probe_duration(&out_path)
                    .await
                    .or(trimmed_duration)
                    .or(duration);
                (processed, final_dur)
            }
            _ => (raw, duration),
        },
        _ => (raw, duration),
    };

    let _ = tokio::fs::remove_file(&in_path).await;
    let _ = tokio::fs::remove_file(&out_path).await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_strips_tracking_params() {
        let p = parse_instagram_url(
            "https://www.instagram.com/reel/DbqgNZoyeB3/?igsh=abc&utm_source=ig_web_copy_link&fbclid=123",
        )
        .unwrap();
        assert_eq!(p.code, "DbqgNZoyeB3");
        assert_eq!(p.clean_url, "https://www.instagram.com/reel/DbqgNZoyeB3/");

        let p2 = parse_instagram_url("https://instagr.am/p/Ab-c_1/?igshid=xyz").unwrap();
        assert_eq!(p2.code, "Ab-c_1");
        assert_eq!(p2.clean_url, "https://www.instagram.com/p/Ab-c_1/");

        assert!(parse_instagram_url("https://evil.instagram.com/reel/DbqgNZoyeB3/").is_none());
        assert!(parse_instagram_url("https://example.com/reel/DbqgNZoyeB3/").is_none());
        assert!(parse_instagram_url("https://www.instagram.com/stories/user/123/").is_none());
    }

    #[test]
    fn enforces_cdn_host_allowlist() {
        assert!(is_allowed_video_url(
            &Url::parse("https://scontent-arn2-1.cdninstagram.com/v/clip.mp4").unwrap()
        ));
        assert!(is_allowed_video_url(
            &Url::parse("https://video.fbcdn.net/v/clip.mp4").unwrap()
        ));
        assert!(!is_allowed_video_url(
            &Url::parse("http://scontent.cdninstagram.com/v/clip.mp4").unwrap()
        ));
        assert!(!is_allowed_video_url(
            &Url::parse("https://cdninstagram.com.evil.test/v/clip.mp4").unwrap()
        ));
        assert!(!is_allowed_video_url(
            &Url::parse("https://127.0.0.1/v/clip.mp4").unwrap()
        ));
    }

    #[test]
    fn extracts_escaped_video_url() {
        let sample = r#"{"contextJSON":"{\"video_url\":\"https:\\\/\\\/scontent.cdninstagram.com\\\/clip.mp4?oe=1\\u0026oh=2\"}"}"#;
        assert_eq!(
            extract_video_url_from_text(sample).as_deref(),
            Some("https://scontent.cdninstagram.com/clip.mp4?oe=1&oh=2")
        );
    }
}