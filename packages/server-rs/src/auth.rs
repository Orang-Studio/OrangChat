use argon2::{Algorithm, Argon2, Params, Version};
use password_hash::phc::{PasswordHash, SaltString};
use password_hash::{PasswordHasher, PasswordVerifier};
use axum_extra::extract::cookie::{Cookie, SameSite};
use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
const ISSUER: &str = "orangchat";
pub const REFRESH_COOKIE: &str = "oc_refresh";
const COOKIE_PATH: &str = "/api/auth";

fn argon2() -> Argon2<'static> {
    let params = Params::new(19_456, 2, 1, None).expect("valid argon2 params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn hash_password(plain: &str) -> AppResult<String> {
    let salt = SaltString::generate();
    argon2()
        .hash_password_with_salt(plain.as_bytes(), salt.as_ref().as_bytes())
        .map(|h: PasswordHash| h.to_string())
        .map_err(|e| AppError::Internal(format!("hash error: {e}")))
}

pub fn verify_password(hash: &str, plain: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(plain.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AccessClaims {
    pub sub: String,
    pub username: String,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RefreshClaims {
    pub sub: String,
    pub jti: String,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
}

fn validation() -> Validation {
    let mut v = Validation::new(jsonwebtoken::Algorithm::HS256);
    v.set_issuer(&[ISSUER]);
    v.validate_aud = false;
    v
}

pub fn sign_access_token(cfg: &Config, user_id: &str, username: &str) -> AppResult<String> {
    let now = Utc::now().timestamp();
    let claims = AccessClaims {
        sub: user_id.to_string(),
        username: username.to_string(),
        iss: ISSUER.to_string(),
        iat: now,
        exp: now + cfg.access_ttl_seconds,
    };
    let key = EncodingKey::from_secret(cfg.jwt_access_secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("jwt sign: {e}")))?;
    encode(&Header::default(), &claims, &key)
        .map_err(|e| AppError::Internal(format!("jwt sign: {e}")))
}

pub fn sign_refresh_token(cfg: &Config, user_id: &str) -> AppResult<(String, String)> {
    let (token, jti, _) = sign_refresh_token_with_exp(cfg, user_id)?;
    Ok((token, jti))
}

pub fn sign_refresh_token_with_exp(cfg: &Config, user_id: &str) -> AppResult<(String, String, i64)> {
    let jti = uuid::Uuid::new_v4().to_string();
    let exp = Utc::now().timestamp() + cfg.refresh_ttl_seconds;
    let token = sign_refresh_token_for_exp(cfg, user_id, &jti, exp)?;
    Ok((token, jti, exp))
}

pub fn sign_refresh_token_for_exp(
    cfg: &Config,
    user_id: &str,
    jti: &str,
    exp: i64,
) -> AppResult<String> {
    let now = Utc::now().timestamp();
    let claims = RefreshClaims {
        sub: user_id.to_string(),
        jti: jti.to_string(),
        iss: ISSUER.to_string(),
        iat: now,
        exp,
    };
    let key = EncodingKey::from_secret(cfg.jwt_refresh_secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("jwt sign: {e}")))?;
    encode(&Header::default(), &claims, &key)
        .map_err(|e| AppError::Internal(format!("jwt sign: {e}")))
}

pub fn verify_access_token(cfg: &Config, token: &str) -> AppResult<AccessClaims> {
    let key = DecodingKey::from_secret(cfg.jwt_access_secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("jwt verify: {e}")))?;
    decode::<AccessClaims>(token, &key, &validation())
        .map(|d| d.claims)
        .map_err(|_| AppError::Unauthorized("Invalid or expired access token".into()))
}

pub async fn verify_access_token_with_epoch(state: &AppState, token: &str) -> AppResult<AccessClaims> {
    let claims = verify_access_token(&state.config, token)?;
    let key = format!("access_epoch:{}", claims.sub);
    let epoch: Option<i64> = {
        let mut con = state.rd();
        con.get(&key).await.ok().flatten()
    };
    if let Some(epoch) = epoch {
        if claims.iat < epoch {
            return Err(AppError::Unauthorized("Invalid or expired access token".into()));
        }
    }
    Ok(claims)
}

pub async fn bump_access_epoch(state: &AppState, user_id: &str) -> AppResult<()> {
    let now = Utc::now().timestamp();
    let key = format!("access_epoch:{user_id}");
    let ttl = (state.config.access_ttl_seconds + 60) as u64;
    let mut con = state.rd();
    let _: () = con.set_ex(&key, now, ttl).await?;
    Ok(())
}

pub fn verify_refresh_token(cfg: &Config, token: &str) -> AppResult<RefreshClaims> {
    let key = DecodingKey::from_secret(cfg.jwt_refresh_secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("jwt verify: {e}")))?;
    decode::<RefreshClaims>(token, &key, &validation())
        .map(|d| d.claims)
        .map_err(|_| AppError::Unauthorized("Invalid refresh token".into()))
}

fn key(jti: &str) -> String {
    format!("refresh:{jti}")
}
fn rotation_lock_key(jti: &str) -> String {
    format!("refresh:rot:{jti}")
}
fn user_set(user_id: &str) -> String {
    format!("refresh:user:{user_id}")
}

pub const ROTATED_GRACE_SECONDS: i64 = 15;
const ROTATED_REPLAY_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;
const ROTATION_CLAIM_TTL_SECONDS: u64 = 30;
const MAX_CHAIN_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshReplayDecision {
    AllowGraceReplay,
    RevokeTheft,
}

pub fn classify_rotated_replay(
    rotated_at: Option<i64>,
    now: i64,
    successor_live: bool,
    grace_seconds: i64,
) -> RefreshReplayDecision {
    if !successor_live {
        return RefreshReplayDecision::RevokeTheft;
    }
    match rotated_at {
        Some(at) if now <= at.saturating_add(grace_seconds) => {
            RefreshReplayDecision::AllowGraceReplay
        }
        _ => RefreshReplayDecision::RevokeTheft,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotationClaim {
    pub successor: String,
    pub rotated_at: i64,
    pub successor_exp: i64,
}

#[derive(Debug, Clone)]
pub enum RotationClaimResult {
    Won(RotationClaim),
    Lost(RotationClaim),
}

pub async fn claim_refresh_rotation(
    state: &AppState,
    jti: &str,
) -> AppResult<RotationClaimResult> {
    let now = Utc::now().timestamp();
    let candidate = RotationClaim {
        successor: uuid::Uuid::new_v4().to_string(),
        rotated_at: now,
        successor_exp: now + state.config.refresh_ttl_seconds,
    };
    let encoded = serde_json::to_string(&candidate)
        .map_err(|e| AppError::Internal(format!("session: {e}")))?;

    let mut con = state.rd();
    let lock_key = rotation_lock_key(jti);
    let set_ok: Option<String> = redis::cmd("SET")
        .arg(&lock_key)
        .arg(&encoded)
        .arg("NX")
        .arg("EX")
        .arg(ROTATION_CLAIM_TTL_SECONDS)
        .query_async(&mut con)
        .await?;

    if set_ok.is_some() {
        return Ok(RotationClaimResult::Won(candidate));
    }

    let existing: Option<String> = con.get(&lock_key).await?;
    if let Some(claim) = existing.and_then(|raw| serde_json::from_str::<RotationClaim>(&raw).ok()) {
        return Ok(RotationClaimResult::Lost(claim));
    }

    Ok(RotationClaimResult::Won(candidate))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub user_id: String,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotated_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotated_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub successor_exp: Option<i64>,
}

pub async fn read_session(state: &AppState, jti: &str) -> AppResult<Option<SessionRecord>> {
    let mut con = state.rd();
    let stored: Option<String> = con.get(key(jti)).await?;
    Ok(stored.map(|raw| {
        serde_json::from_str::<SessionRecord>(&raw).unwrap_or(SessionRecord {
            user_id: raw,
            user_agent: None,
            ip: None,
            created_at: None,
            last_seen_at: None,
            rotated_to: None,
            rotated_at: None,
            successor_exp: None,
        })
    }))
}

pub async fn register_refresh_token(
    state: &AppState,
    jti: &str,
    user_id: &str,
    user_agent: Option<String>,
    ip: Option<String>,
    created_at: Option<String>,
) -> AppResult<()> {
    let ttl = state.config.refresh_ttl_seconds;
    let now = Utc::now().to_rfc3339();
    let record = SessionRecord {
        user_id: user_id.to_string(),
        user_agent,
        ip,
        created_at: Some(created_at.unwrap_or_else(|| now.clone())),
        last_seen_at: Some(now),
        rotated_to: None,
        rotated_at: None,
        successor_exp: None,
    };
    let encoded =
        serde_json::to_string(&record).map_err(|e| AppError::Internal(format!("session: {e}")))?;

    let mut con = state.rd();
    let _: () = con.set_ex(key(jti), encoded, ttl as u64).await?;
    let _: () = con.sadd(user_set(user_id), jti).await?;
    let _: () = con.expire(user_set(user_id), ttl).await?;
    Ok(())
}

pub async fn is_refresh_token_valid(state: &AppState, jti: &str, user_id: &str) -> AppResult<bool> {
    Ok(read_session(state, jti)
        .await?
        .is_some_and(|s| s.user_id == user_id && s.rotated_to.is_none()))
}

pub async fn mark_refresh_token_rotated(
    state: &AppState,
    jti: &str,
    user_id: &str,
    successor: &str,
    rotated_at: i64,
    successor_exp: i64,
) -> AppResult<()> {
    let record = SessionRecord {
        user_id: user_id.to_string(),
        user_agent: None,
        ip: None,
        created_at: None,
        last_seen_at: None,
        rotated_to: Some(successor.to_string()),
        rotated_at: Some(rotated_at),
        successor_exp: Some(successor_exp),
    };
    let encoded =
        serde_json::to_string(&record).map_err(|e| AppError::Internal(format!("session: {e}")))?;
    let ttl = ROTATED_REPLAY_TTL_SECONDS.min(state.config.refresh_ttl_seconds);

    let mut con = state.rd();
    let _: () = con.set_ex(key(jti), encoded, ttl as u64).await?;
    let _: () = con.srem(user_set(user_id), jti).await?;
    Ok(())
}

pub async fn revoke_session_chain(
    state: &AppState,
    start_jti: &str,
    user_id: &str,
) -> AppResult<usize> {
    let mut current = Some(start_jti.to_string());
    let mut revoked = 0;
    for _ in 0..MAX_CHAIN_DEPTH {
        let Some(jti) = current else { break };
        let next = read_session(state, &jti)
            .await?
            .filter(|s| s.user_id == user_id)
            .and_then(|s| s.rotated_to);
        revoke_refresh_token(state, &jti, user_id).await?;
        revoked += 1;
        current = next;
    }
    Ok(revoked)
}

pub async fn list_sessions(
    state: &AppState,
    user_id: &str,
) -> AppResult<Vec<(String, SessionRecord)>> {
    let jtis: Vec<String> = {
        let mut con = state.rd();
        con.smembers(user_set(user_id)).await?
    };

    let mut out = Vec::new();
    for jti in jtis {
        match read_session(state, &jti).await? {
            Some(record) if record.user_id == user_id && record.rotated_to.is_none() => {
                out.push((jti, record))
            }
            Some(_) => {}
            None => {
                let mut con = state.rd();
                let _: () = con.srem(user_set(user_id), &jti).await?;
            }
        }
    }
    out.sort_by(|a, b| b.1.created_at.cmp(&a.1.created_at));
    Ok(out)
}

pub async fn revoke_refresh_token(state: &AppState, jti: &str, user_id: &str) -> AppResult<()> {
    let mut con = state.rd();
    let _: () = con.del(key(jti)).await?;
    let _: () = con.del(rotation_lock_key(jti)).await?;
    let _: () = con.srem(user_set(user_id), jti).await?;
    Ok(())
}

pub async fn revoke_all_refresh_tokens(
    state: &AppState,
    user_id: &str,
    except_jti: Option<&str>,
) -> AppResult<usize> {
    let mut con = state.rd();
    let jtis: Vec<String> = con.smembers(user_set(user_id)).await?;

    let mut revoked = 0;
    for jti in jtis {
        if Some(jti.as_str()) == except_jti {
            continue;
        }
        let _: () = con.del(key(&jti)).await?;
        let _: () = con.srem(user_set(user_id), &jti).await?;
        revoked += 1;
    }
    Ok(revoked)
}

pub fn set_refresh_cookie(cfg: &Config, token: String) -> Cookie<'static> {
    Cookie::build((REFRESH_COOKIE, token))
        .http_only(true)
        .secure(cfg.is_prod())
        .same_site(SameSite::Lax)
        .path(COOKIE_PATH)
        .max_age(time::Duration::seconds(cfg.refresh_ttl_seconds))
        .build()
}

pub fn clear_refresh_cookie(cfg: &Config) -> Cookie<'static> {
    Cookie::build((REFRESH_COOKIE, ""))
        .http_only(true)
        .secure(cfg.is_prod())
        .same_site(SameSite::Lax)
        .path(COOKIE_PATH)
        .max_age(time::Duration::seconds(0))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config {
            node_env: "test".into(),
            port: 3001,
            client_origin: "https://chat.oranges.lt".into(),
            android_origins: vec![],
            database_url: String::new(),
            redis_url: String::new(),
            jwt_access_secret: "test-access-secret".into(),
            jwt_refresh_secret: "test-refresh-secret".into(),
            access_ttl_seconds: 900,
            refresh_ttl_seconds: 3600,
            recaptcha_site_key: None,
            recaptcha_secret_key: None,
            resend_api_key: None,
            email_from: String::new(),
            google_client_id: None,
            google_client_secret: None,
            discord_client_id: None,
            discord_client_secret: None,
            microsoft_client_id: None,
            microsoft_client_secret: None,
            microsoft_tenant: "common".into(),
            apple_client_id: None,
            apple_client_secret: None,
            apple_team_id: None,
            apple_key_id: None,
            apple_private_key: None,
            facebook_client_id: None,
            facebook_client_secret: None,
            oauth_redirect_base: String::new(),
            github_client_id: None,
            github_client_secret: None,
            gitlab_client_id: None,
            gitlab_client_secret: None,
            spotify_client_id: None,
            spotify_client_secret: None,
            twitch_client_id: None,
            twitch_client_secret: None,
            youtube_client_id: None,
            youtube_client_secret: None,
            reddit_client_id: None,
            reddit_client_secret: None,
            x_client_id: None,
            x_client_secret: None,
            steam_api_key: None,
            livekit_url: None,
            livekit_api_key: None,
            livekit_api_secret: None,
            cloudinary_cloud_name: None,
            cloudinary_api_key: None,
            cloudinary_api_secret: None,
            attachment_encryption_key: None,
            openai_api_key: None,
            vapid_public_key: None,
            vapid_private_key: None,
            vapid_subject: None,
            fcm_service_account: None,
            orangmove_api_url: String::new(),
            badges_file: String::new(),
            i18n_dir: String::new(),
            widgets_file: String::new(),
            name_fonts_file: String::new(),
            update_policy: Default::default(),
            trusted_proxies: vec![],
        }
    }

    #[test]
    fn grace_window_allows_concurrent_replay_while_successor_is_live() {
        let t0 = 1_700_000_000;
        assert_eq!(
            classify_rotated_replay(Some(t0), t0, true, ROTATED_GRACE_SECONDS),
            RefreshReplayDecision::AllowGraceReplay
        );
        assert_eq!(
            classify_rotated_replay(
                Some(t0),
                t0 + ROTATED_GRACE_SECONDS,
                true,
                ROTATED_GRACE_SECONDS
            ),
            RefreshReplayDecision::AllowGraceReplay
        );
    }

    #[test]
    fn replay_after_grace_window_triggers_theft_revocation() {
        let t0 = 1_700_000_000;
        assert_eq!(
            classify_rotated_replay(
                Some(t0),
                t0 + ROTATED_GRACE_SECONDS + 1,
                true,
                ROTATED_GRACE_SECONDS
            ),
            RefreshReplayDecision::RevokeTheft
        );
    }

    #[test]
    fn replay_after_successor_rotated_triggers_theft_revocation_even_within_grace() {
        let t0 = 1_700_000_000;
        assert_eq!(
            classify_rotated_replay(Some(t0), t0 + 1, false, ROTATED_GRACE_SECONDS),
            RefreshReplayDecision::RevokeTheft
        );
        assert_eq!(
            classify_rotated_replay(None, t0 + 1, true, ROTATED_GRACE_SECONDS),
            RefreshReplayDecision::RevokeTheft
        );
    }

    #[test]
    fn refresh_token_preserves_explicit_expiry_without_extending() {
        let cfg = test_config();
        let fixed_exp = Utc::now().timestamp() + 1234;
        let token = sign_refresh_token_for_exp(&cfg, "user-1", "jti-1", fixed_exp).unwrap();
        let claims = verify_refresh_token(&cfg, &token).unwrap();
        assert_eq!(claims.sub, "user-1");
        assert_eq!(claims.jti, "jti-1");
        assert_eq!(claims.exp, fixed_exp);
    }

    #[test]
    fn legacy_session_record_without_grace_fields_deserializes() {
        let raw = r#"{"user_id":"u1","rotated_to":"jti-2"}"#;
        let rec: SessionRecord = serde_json::from_str(raw).unwrap();
        assert_eq!(rec.user_id, "u1");
        assert_eq!(rec.rotated_to.as_deref(), Some("jti-2"));
        assert_eq!(rec.rotated_at, None);
        assert_eq!(rec.successor_exp, None);
    }
}