use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use url::Url;

use crate::dto::ActivityDto;
use crate::error::AppResult;
use crate::http::link_previews::resolve_public_destination;
use crate::http::media_proxy::sign_media_url;
use crate::services::{game, presence};
use crate::state::AppState;

pub const KINDS: [&str; 2] = ["music", "app"];

const MAX_TEXT: usize = 128;
const MAX_URL: usize = 2048;
const MAX_ACTIVITY_URL: usize = 512;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPayload {
    #[serde(default)]
    pub name: Option<String>,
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

#[derive(Debug, Deserialize)]
pub struct RichPresencePayload {
    pub kind: String,
    #[serde(default)]
    pub activity: Option<ActivityPayload>,
}

fn clean_text(value: Option<&str>) -> Option<String> {
    let cleaned: String = value?
        .chars()
        .filter(|c| {
            !c.is_control()
                && !('\u{202a}'..='\u{202e}').contains(c)
                && !('\u{2066}'..='\u{2069}').contains(c)
        })
        .collect();
    let trimmed = cleaned.trim();
    (!trimmed.is_empty()).then(|| trimmed.chars().take(MAX_TEXT).collect())
}

fn clean_time(value: Option<&str>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value?)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

fn https_url(value: Option<&str>) -> Option<Url> {
    let raw = value?;
    if raw.len() > MAX_URL {
        return None;
    }
    Url::parse(raw).ok().filter(|url| url.scheme() == "https")
}

fn clean_activity_url(value: Option<&str>) -> Option<String> {
    let raw = value?.trim();
    if raw.is_empty() || raw.len() > MAX_ACTIVITY_URL {
        return None;
    }
    let parsed = Url::parse(raw).ok().filter(|url| url.scheme() == "https")?;
    let normalized = parsed.to_string();
    (normalized.len() <= MAX_ACTIVITY_URL).then_some(normalized)
}

pub fn resolve(kind: &str, payload: &ActivityPayload, now: DateTime<Utc>) -> Option<ActivityDto> {
    let kind = KINDS.iter().find(|k| **k == kind)?;
    let name = clean_text(payload.name.as_deref())?;
    let started = clean_time(payload.started_at.as_deref())
        .filter(|t| *t <= now + Duration::minutes(1) && *t >= now - Duration::hours(24));
    let ends = clean_time(payload.ends_at.as_deref())
        .filter(|t| started.is_some_and(|s| *t > s) && *t <= now + Duration::hours(24));
    Some(ActivityDto {
        kind: (*kind).into(),
        name,
        details: clean_text(payload.details.as_deref()),
        source: clean_text(payload.source.as_deref()),
        album: clean_text(payload.album.as_deref()),
        url: clean_activity_url(payload.url.as_deref()),
        image_url: None,
        started_at: started.map(|t| t.to_rfc3339()),
        ends_at: ends.map(|t| t.to_rfc3339()),
    })
}

async fn proxied_image(state: &AppState, raw: Option<&str>) -> Option<String> {
    let url = https_url(raw)?;
    resolve_public_destination(&url).await.ok()?;
    sign_media_url(&state.config.jwt_access_secret, url.as_str()).ok()
}

pub async fn report(
    state: &AppState,
    user_id: &str,
    payload: RichPresencePayload,
) -> AppResult<bool> {
    let Some(kind) = KINDS.iter().find(|k| **k == payload.kind) else {
        return Ok(false);
    };
    let activity = match payload.activity {
        Some(payload) if game::is_enabled(state, user_id).await => {
            match resolve(kind, &payload, Utc::now()) {
                Some(mut activity) => {
                    activity.image_url = proxied_image(state, payload.image_url.as_deref()).await;
                    Some(activity)
                }
                None => None,
            }
        }
        _ => None,
    };
    presence::set_activity(state, user_id, kind, activity).await
}

pub async fn clear(state: &AppState, user_id: &str) -> AppResult<bool> {
    let mut changed = false;
    for kind in KINDS {
        changed |= presence::set_activity(state, user_id, kind, None).await?;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-11-23T20:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn payload(name: &str) -> ActivityPayload {
        ActivityPayload {
            name: Some(name.into()),
            details: Some("The Citrus".into()),
            source: Some("OrangPlayer".into()),
            album: Some("Peel".into()),
            url: None,
            image_url: Some("https://i.scdn.co/image/abc".into()),
            started_at: Some("2026-11-23T19:59:00Z".into()),
            ends_at: Some("2026-11-23T20:02:00Z".into()),
        }
    }

    #[test]
    fn maps_a_track() {
        let a = resolve("music", &payload("Orange Sky"), now()).unwrap();
        assert_eq!(a.kind, "music");
        assert_eq!(a.name, "Orange Sky");
        assert_eq!(a.details.as_deref(), Some("The Citrus"));
        assert_eq!(a.source.as_deref(), Some("OrangPlayer"));
        assert_eq!(a.album.as_deref(), Some("Peel"));
        assert!(a.started_at.is_some() && a.ends_at.is_some());
        assert!(a.image_url.is_none() && a.url.is_none());
    }

    #[test]
    fn activities_stored_before_source_existed_still_load() {
        let old = r#"{"kind":"listening","name":"Song","details":null,"url":null,"imageUrl":null,"startedAt":null,"endsAt":null}"#;
        let a: ActivityDto = serde_json::from_str(old).unwrap();
        assert!(a.source.is_none() && a.album.is_none());
        assert!(!serde_json::to_string(&a).unwrap().contains("source"));
    }

    #[test]
    fn app_kind_is_kept_and_unknown_kinds_are_refused() {
        assert_eq!(
            resolve("app", &payload("Visual Studio Code"), now())
                .unwrap()
                .kind,
            "app"
        );
        assert!(resolve("game", &payload("Song"), now()).is_none());
        assert!(resolve("listening", &payload("Song"), now()).is_none());
    }

    #[test]
    fn blank_or_control_only_name_is_dropped() {
        assert!(resolve("music", &payload("  \u{202e}\n "), now()).is_none());
        assert!(resolve("music", &ActivityPayload::default(), now()).is_none());
    }

    #[test]
    fn long_text_is_capped() {
        let a = resolve("music", &payload(&"x".repeat(500)), now()).unwrap();
        assert_eq!(a.name.chars().count(), MAX_TEXT);
    }

    #[test]
    fn nonsense_timestamps_are_dropped() {
        let mut p = payload("Song");
        p.started_at = Some("2030-01-01T00:00:00Z".into());
        let a = resolve("music", &p, now()).unwrap();
        assert!(a.started_at.is_none() && a.ends_at.is_none());
        let mut p = payload("Song");
        p.ends_at = Some("2026-11-23T19:00:00Z".into());
        assert!(resolve("music", &p, now()).unwrap().ends_at.is_none());
        let mut p = payload("Song");
        p.started_at = Some("not a date".into());
        assert!(resolve("music", &p, now()).unwrap().started_at.is_none());
    }

    #[test]
    fn only_https_artwork_is_considered() {
        assert!(https_url(Some("http://i.scdn.co/a")).is_none());
        assert!(https_url(Some("file:///etc/passwd")).is_none());
        assert!(https_url(Some("https://i.ytimg.com/vi/x/hq.jpg")).is_some());
    }

    #[test]
    fn activity_url_accepts_https_up_to_512_chars() {
        let mut p = payload("Orange Sky");
        p.url = Some("https://open.spotify.com/track/123".into());
        let a = resolve("music", &p, now()).unwrap();
        assert_eq!(a.url.as_deref(), Some("https://open.spotify.com/track/123"));

        p.url = Some("http://insecure.example/track".into());
        assert!(resolve("music", &p, now()).unwrap().url.is_none());

        p.url = Some("javascript:alert(1)".into());
        assert!(resolve("music", &p, now()).unwrap().url.is_none());

        p.url = Some(format!("https://example.com/{}", "a".repeat(500)));
        assert!(resolve("music", &p, now()).unwrap().url.is_none());
    }
}