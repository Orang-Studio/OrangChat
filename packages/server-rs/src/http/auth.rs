use axum::extract::{DefaultBodyLimit, Form, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::Utc;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use subtle::ConstantTimeEq;
use crate::auth::*;
use crate::auth_security::{captcha_required, random_email_code, random_token, token_hash, valid_email_code, verify_recaptcha,};
use crate::dto::{to_self_user, to_user, SelfUserDto};
use crate::error::{AppError, AppResult};
use crate::http::{bad_request, valid_email, valid_username, AuthUser, ClientIp};
use crate::ids::cuid;
use crate::models::UserRow;
use crate::oauth;
use crate::services::{account, badge, e2ee, membership, passkey, presence, profile_widget, qr, rate_limit, server, totp, user,};
use crate::state::AppState;
const OAUTH_STATE_COOKIE: &str = "oc_oauth_state";
const OAUTH_CLIENT_COOKIE: &str = "oc_oauth_client";
const ANDROID_OAUTH_CLIENT: &str = "android";
const ANDROID_OAUTH_REDIRECT_PATH: &str = "/auth/mobile/callback";
const OAUTH_2FA_TTL_SECS: u64 = 300;
const OAUTH_DESKTOP_PENDING_TTL_SECS: u64 = 300;
const OAUTH_DESKTOP_RESULT_TTL_SECS: u64 = 120;
const AUTH_APPROVAL_TTL_SECS: u64 = 120;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/signup", post(signup))
        .route("/login", post(login))
        .route("/login/email-2fa", post(verify_email_2fa))
        .route("/login/email-2fa/resend", post(resend_email_2fa))
        .route("/2fa/approval/request", post(approval_request))
        .route("/2fa/approval/pending", get(approval_pending))
        .route("/2fa/approval/{approvalId}/status", get(approval_status))
        .route("/2fa/approval/{approvalId}/respond", post(approval_respond))
        .route("/oauth/providers", get(oauth_providers))
        .route("/oauth/desktop/start", post(oauth_desktop_start))
        .route("/oauth/desktop/poll", get(oauth_desktop_poll))
        .route("/oauth/2fa", post(verify_oauth_2fa))
        .route("/passkey/start", post(passkey_start))
        .route("/passkey/finish", post(passkey_finish))
        .route("/verify-email", get(verify_email))
        .route("/verify-email/resend", post(resend_verification))
        .route("/recaptcha/config", get(recaptcha_config))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/me", get(get_me).patch(patch_me))
        .route("/oauth/{provider}", get(oauth_start))
        .route(
            "/oauth/{provider}/callback",
            get(oauth_callback_get).post(oauth_callback_post),
        )
        .route("/qr/start", post(qr_start).layer(DefaultBodyLimit::max(4096)))
        .route("/qr/poll", get(qr_poll))
        .route("/qr/scan", post(qr_scan))
        .route("/qr/approve", post(qr_approve))
        .route(
            "/sessions",
            get(list_sessions).delete(revoke_other_sessions),
        )
        .route("/sessions/{jti}", axum::routing::delete(revoke_session))
        .route("/lockdown", post(set_lockdown))
}

async fn set_lockdown(
    State(state): State<AppState>,
    user: AuthUser,
    jar: CookieJar,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    let on = body.get("on").and_then(Value::as_bool).unwrap_or(false);

    let row: UserRow = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(&user.user_id)
        .fetch_one(&state.pool)
        .await?;

    if !on {
        rate_limit::check(&state, "2fa", &user.user_id, rate_limit::TOTP_PER_USER).await?;
        if let Some(hash) = row.password_hash.as_deref() {
            let supplied = body.get("password").and_then(Value::as_str).unwrap_or("");
            if !verify_password(hash, supplied) {
                return Err(AppError::Unauthorized("Incorrect password".into()));
            }
        }
    }

    let current = current_jti(&state, &jar);
    let revoked = account::set_lockdown(&state, &user.user_id, on, current.as_deref()).await?;
    Ok(Json(json!({ "lockdown": on, "sessionsRevoked": revoked })))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrStartBody {
    #[serde(default)]
    ik_sig_pub: Option<String>,
    #[serde(default)]
    ik_dh_pub: Option<String>,
    #[serde(default)]
    device_name: Option<String>,
    #[serde(default)]
    platform: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrApproveE2eeBody {
    transfer_id: String,
    authorized_by: String,
    authorization_sig: String,
    log: e2ee::LogEntryInput,
    encrypted_bundle: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrApproveBody {
    #[serde(default)]
    token: String,
    #[serde(default)]
    e2ee: Option<QrApproveE2eeBody>,
}

async fn qr_start(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    ClientIp(ip): ClientIp,
    body: axum::body::Bytes,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "qr:start", &ip, rate_limit::LOGIN_PER_IP).await?;
    let parsed: QrStartBody = if body.is_empty() {
        QrStartBody::default()
    } else {
        Json::<QrStartBody>::from_bytes(&body)
            .map_err(|_| bad_request("Invalid JSON body"))?
            .0
    };

    let e2ee_request = match (
        parsed.ik_sig_pub.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        parsed.ik_dh_pub.as_deref().map(str::trim).filter(|s| !s.is_empty()),
    ) {
        (Some(ik_sig_pub), Some(ik_dh_pub)) => {
            e2ee::validate_device_keys(ik_sig_pub, ik_dh_pub)?;
            let device_name = parsed
                .device_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(64).collect::<String>());
            let platform = parsed
                .platform
                .as_deref()
                .map(str::trim)
                .filter(|s| matches!(*s, "web" | "android" | "desktop"))
                .map(String::from);
            Some(qr::QrE2eeRequest {
                transfer_id: e2ee::new_transfer_id(),
                ik_sig_pub: ik_sig_pub.to_string(),
                ik_dh_pub: ik_dh_pub.to_string(),
                device_name,
                platform,
            })
        }
        (None, None) => None,
        _ => {
            return Err(bad_request(
                "Both ikSigPub and ikDhPub are required for E2EE QR transfer",
            ))
        }
    };

    let transfer_id = e2ee_request.as_ref().map(|r| r.transfer_id.clone());
    let device = DeviceInfo::new(&headers, &ip);
    let (token, expires_in) = qr::start(&state, device.user_agent, device.ip, e2ee_request).await?;
    let mut out = json!({ "token": token, "expiresIn": expires_in });
    if let Some(tid) = transfer_id {
        out["transferId"] = json!(tid);
    }
    Ok(Json(out))
}

async fn qr_poll(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> AppResult<impl IntoResponse> {
    rate_limit::check(&state, "qr:poll", &ip, rate_limit::QR_POLL_PER_IP).await?;
    let token = params.get("token").map(String::as_str).unwrap_or_default();
    match qr::poll(&state, token).await? {
        qr::PollResult::Pending => Ok((jar, Json(json!({ "status": "pending" }))).into_response()),
        qr::PollResult::Scanned => Ok((jar, Json(json!({ "status": "scanned" }))).into_response()),
        qr::PollResult::Expired => Ok((jar, Json(json!({ "status": "expired" }))).into_response()),
        qr::PollResult::Approved {
            user_id,
            e2ee_transfer,
        } => {
            let user: UserRow = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
                .bind(&user_id)
                .fetch_one(&state.pool)
                .await?;
            if user.lockdown_at.is_some() || user.deleted_at.is_some() {
                tracing::warn!(
                    event = "auth.login.failed",
                    user_id = %user.id,
                    method = "qr",
                    reason = "account_locked_or_deleted",
                    "qr login rejected"
                );
                return Ok((jar, Json(json!({ "status": "expired" }))).into_response());
            }
            let (result, cookie) =
                issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
            tracing::info!(
                event = "auth.login.ok",
                user_id = %user.id,
                method = "qr",
                "user signed in"
            );
            let mut payload = json!({ "status": "approved", "session": result });
            if let Some(transfer) = e2ee_transfer {
                payload["e2eeTransfer"] = json!(transfer);
            }
            Ok((jar.add(cookie), Json(payload)).into_response())
        }
    }
}

async fn qr_scan(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    let token = body
        .get("token")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let scanned = qr::scan(&state, token, &user.user_id).await?;
    let mut out = json!({
        "ok": true,
        "userAgent": scanned.user_agent,
        "ip": scanned.ip,
    });
    if let Some(req) = scanned.e2ee_request {
        let log_head = e2ee::log_head(&state, &user.user_id).await?;
        out["e2ee"] = json!({
            "transferId": req.transfer_id,
            "ikSigPub": req.ik_sig_pub,
            "ikDhPub": req.ik_dh_pub,
            "deviceName": req.device_name,
            "platform": req.platform,
            "logHead": log_head,
        });
    }
    Ok(Json(out))
}

async fn qr_approve(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<QrApproveBody>,
) -> AppResult<Json<Value>> {
    let e2ee_transfer = if let Some(e2ee_in) = body.e2ee {
        let pending_req = qr::read_pending_e2ee_request(&state, &body.token)
            .await?
            .ok_or_else(|| {
                bad_request("This QR login did not request an E2EE device transfer")
            })?;
        if pending_req.transfer_id != e2ee_in.transfer_id {
            return Err(bad_request("transferId does not match this QR login"));
        }
        e2ee::owned_active_device(&state, &user.user_id, &e2ee_in.authorized_by).await?;
        let (ik_sig_pub, ik_dh_pub) =
            e2ee::validate_device_keys(&pending_req.ik_sig_pub, &pending_req.ik_dh_pub)?;
        let (grant, _ttl) = e2ee::issue_transfer_grant(
            &state,
            &user.user_id,
            &e2ee_in.transfer_id,
            &ik_sig_pub,
            &ik_dh_pub,
        )
        .await?;
        e2ee::put_transfer_blob(
            &state,
            &e2ee_in.transfer_id,
            "bundle",
            &e2ee_in.encrypted_bundle,
        )
        .await?;
        Some(qr::QrE2eeTransfer {
            transfer_id: e2ee_in.transfer_id,
            grant,
            authorized_by: e2ee_in.authorized_by,
            authorization_sig: e2ee_in.authorization_sig,
            log: e2ee_in.log,
            device_name: pending_req.device_name,
            platform: pending_req.platform,
        })
    } else {
        None
    };

    qr::approve(&state, &body.token, &user.user_id, e2ee_transfer).await?;
    Ok(Json(json!({ "ok": true })))
}

fn current_jti(state: &AppState, jar: &CookieJar) -> Option<String> {
    let token = jar.get(REFRESH_COOKIE)?.value().to_string();
    verify_refresh_token(&state.config, &token)
        .ok()
        .map(|c| c.jti)
}

async fn list_sessions(
    State(state): State<AppState>,
    user: AuthUser,
    jar: CookieJar,
) -> AppResult<Json<Value>> {
    let current = current_jti(&state, &jar);
    let sessions: Vec<Value> = crate::auth::list_sessions(&state, &user.user_id)
        .await?
        .into_iter()
        .map(|(jti, s)| {
            json!({
                "id": jti,
                "current": Some(&jti) == current.as_ref(),
                "userAgent": s.user_agent,
                "ip": s.ip,
                "createdAt": s.created_at,
                "lastSeenAt": s.last_seen_at,
            })
        })
        .collect();
    Ok(Json(json!({ "sessions": sessions })))
}

async fn revoke_session(
    State(state): State<AppState>,
    user: AuthUser,
    Path(jti): Path<String>,
) -> AppResult<Json<Value>> {
    if !is_refresh_token_valid(&state, &jti, &user.user_id).await? {
        return Err(AppError::NotFound("No such session".into()));
    }
    revoke_refresh_token(&state, &jti, &user.user_id).await?;
    Ok(Json(json!({ "revoked": 1 })))
}

async fn revoke_other_sessions(
    State(state): State<AppState>,
    user: AuthUser,
    jar: CookieJar,
) -> AppResult<Json<Value>> {
    let current = current_jti(&state, &jar);
    let revoked = revoke_all_refresh_tokens(&state, &user.user_id, current.as_deref()).await?;
    Ok(Json(json!({ "revoked": revoked })))
}

#[derive(Default)]
struct DeviceInfo {
    user_agent: Option<String>,
    ip: Option<String>,
    created_at: Option<String>,
}

impl DeviceInfo {
    fn new(headers: &axum::http::HeaderMap, ip: &str) -> Self {
        Self {
            user_agent: headers
                .get(axum::http::header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.chars().take(400).collect()),
            ip: Some(ip.to_string()).filter(|s| s != "unknown"),
            created_at: None,
        }
    }

    fn inheriting(mut self, created_at: Option<String>) -> Self {
        self.created_at = created_at;
        self
    }
}

async fn issue_session(
    state: &AppState,
    user: &UserRow,
    device: DeviceInfo,
) -> AppResult<(Value, Cookie<'static>)> {
    let (result, cookie, _) = issue_session_with_jti(state, user, device).await?;
    Ok((result, cookie))
}

struct IssuedSession {
    access_token: String,
    refresh_token: String,
    user: SelfUserDto,
    cookie: Cookie<'static>,
}

async fn issue_session_parts(
    state: &AppState,
    user: &UserRow,
    device: DeviceInfo,
) -> AppResult<IssuedSession> {
    let (refresh_token, jti) = sign_refresh_token(&state.config, &user.id)?;
    register_refresh_token(
        state,
        &jti,
        &user.id,
        device.user_agent,
        device.ip,
        device.created_at,
    )
    .await?;
    let access_token = sign_access_token(&state.config, &user.id, &user.username)?;
    let cookie = set_refresh_cookie(&state.config, refresh_token.clone());
    Ok(IssuedSession {
        access_token,
        refresh_token,
        user: to_self_user(user),
        cookie,
    })
}

async fn issue_session_with_jti(
    state: &AppState,
    user: &UserRow,
    device: DeviceInfo,
) -> AppResult<(Value, Cookie<'static>, String)> {
    let (refresh, jti) = sign_refresh_token(&state.config, &user.id)?;
    register_refresh_token(
        state,
        &jti,
        &user.id,
        device.user_agent,
        device.ip,
        device.created_at,
    )
    .await?;
    let (result, cookie) = session_response(state, user, refresh)?;
    Ok((result, cookie, jti))
}

fn session_response(
    state: &AppState,
    user: &UserRow,
    refresh: String,
) -> AppResult<(Value, Cookie<'static>)> {
    let access = sign_access_token(&state.config, &user.id, &user.username)?;
    let cookie = set_refresh_cookie(&state.config, refresh);
    let result = json!({
        "user": to_self_user(user),
        "tokens": { "accessToken": access, "expiresIn": state.config.access_ttl_seconds },
    });
    Ok((result, cookie))
}

async fn issue_email_verification(state: &AppState, user: &UserRow) -> AppResult<()> {
    let token = random_token();
    sqlx::query(r#"UPDATE "EmailVerification" SET "usedAt" = now() WHERE "userId" = $1 AND "usedAt" IS NULL"#)
        .bind(&user.id).execute(&state.pool).await?;
    sqlx::query(r#"INSERT INTO "EmailVerification" (id, "userId", "tokenHash", "expiresAt") VALUES ($1, $2, $3, now() + interval '24 hours')"#)
        .bind(cuid()).bind(&user.id).bind(token_hash(&token)).execute(&state.pool).await?;
    crate::services::email::send_verification(&state.config, &user.email, &token).await
}

pub(super) async fn store_email_login_code(
    state: &AppState,
    user_id: &str,
    code: &str,
    login_token: &str,
) -> AppResult<()> {
    sqlx::query(
        r#"UPDATE "EmailLoginCode" SET "usedAt" = now() WHERE "userId" = $1 AND "usedAt" IS NULL"#,
    )
    .bind(user_id)
    .execute(&state.pool)
    .await?;
    sqlx::query(r#"INSERT INTO "EmailLoginCode" (id, "userId", "codeHash", "loginTokenHash", "expiresAt") VALUES ($1, $2, $3, $4, now() + interval '10 minutes')"#)
        .bind(cuid()).bind(user_id).bind(hash_password(code)?).bind(token_hash(login_token)).execute(&state.pool).await?;
    Ok(())
}

pub(super) async fn issue_email_login_code(
    state: &AppState,
    user: &UserRow,
    login_token: &str,
) -> AppResult<()> {
    let code = random_email_code();
    store_email_login_code(state, &user.id, &code, login_token).await?;
    crate::services::email::send_login_code(&state.config, &user.email, &code).await
}

pub(super) async fn verify_email_login_code(
    state: &AppState,
    login_token: &str,
    code: &str,
) -> AppResult<()> {
    if !valid_email_code(code) || login_token.is_empty() {
        return Err(AppError::Unauthorized("Invalid or expired code".into()));
    }
    let row: Option<UserRow> = sqlx::query_as(r#"SELECT u.* FROM "User" u JOIN "EmailLoginCode" c ON c."userId" = u.id WHERE c."loginTokenHash" = $1 AND c."usedAt" IS NULL AND c."expiresAt" > now() AND c.attempts < 5 AND u."emailVerifiedAt" IS NOT NULL"#).bind(token_hash(login_token)).fetch_optional(&state.pool).await?;
    if row.is_none() {
        return Err(AppError::Unauthorized("Invalid or expired code".into()));
    }
    let hash: String = sqlx::query_scalar(
        r#"SELECT "codeHash" FROM "EmailLoginCode" WHERE "loginTokenHash" = $1"#,
    )
    .bind(token_hash(login_token))
    .fetch_one(&state.pool)
    .await?;
    if !verify_password(&hash, code) {
        sqlx::query(
            r#"UPDATE "EmailLoginCode" SET attempts = attempts + 1 WHERE "loginTokenHash" = $1"#,
        )
        .bind(token_hash(login_token))
        .execute(&state.pool)
        .await?;
        return Err(AppError::Unauthorized("Invalid or expired code".into()));
    }
    sqlx::query(r#"UPDATE "EmailLoginCode" SET "usedAt" = now() WHERE "loginTokenHash" = $1"#)
        .bind(token_hash(login_token))
        .execute(&state.pool)
        .await?;
    Ok(())
}

async fn recaptcha_config(State(state): State<AppState>) -> AppResult<Json<Value>> {
    let enabled =
        state.config.recaptcha_site_key.is_some() && state.config.recaptcha_secret_key.is_some();
    Ok(Json(json!({
        "enabled": enabled,
        "siteKey": enabled.then(|| state.config.recaptcha_site_key.clone()).flatten(),
    })))
}

async fn verify_email(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> AppResult<Redirect> {
    let origin = state.config.client_origin.trim_end_matches('/');
    let token = params.get("token").map(String::as_str).unwrap_or_default().trim();
    if token.is_empty() {
        return Ok(Redirect::to(&format!("{origin}/login?error=verification_expired")));
    }
    let updated = sqlx::query(r#"UPDATE "User" SET "emailVerifiedAt" = COALESCE("emailVerifiedAt", now()) WHERE id = (SELECT "userId" FROM "EmailVerification" WHERE "tokenHash" = $1 AND "usedAt" IS NULL AND "expiresAt" > now())"#)
        .bind(token_hash(token)).execute(&state.pool).await?;
    if updated.rows_affected() == 0 {
        return Ok(Redirect::to(&format!("{origin}/login?error=verification_expired")));
    }
    sqlx::query(r#"UPDATE "EmailVerification" SET "usedAt" = now() WHERE "tokenHash" = $1"#)
        .bind(token_hash(token))
        .execute(&state.pool)
        .await?;
    Ok(Redirect::to(&format!("{origin}/login?verified=1")))
}

async fn resend_verification(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "verify:resend", &ip, rate_limit::EMAIL_PER_IP).await?;
    let email = body
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if valid_email(email) && !email.chars().any(char::is_whitespace) {
        if let Some(user) = sqlx::query_as::<_, UserRow>(
            r#"SELECT * FROM "User" WHERE lower(email) = lower($1) AND "emailVerifiedAt" IS NULL"#,
        )
        .bind(email)
        .fetch_optional(&state.pool)
        .await?
        {
            issue_email_verification(&state, &user).await?;
        }
    }
    Ok(Json(json!({ "ok": true })))
}

async fn verify_email_2fa(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    Json(body): Json<Value>,
) -> AppResult<impl IntoResponse> {
    rate_limit::check(&state, "email-2fa", &ip, rate_limit::EMAIL_2FA_PER_IP).await?;
    let token = body
        .get("loginToken")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let code: String = body
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let row: Option<UserRow> = sqlx::query_as(r#"SELECT u.* FROM "User" u JOIN "EmailLoginCode" c ON c."userId" = u.id WHERE c."loginTokenHash" = $1 AND c."usedAt" IS NULL AND c."expiresAt" > now() AND c.attempts < 5 AND u."emailVerifiedAt" IS NOT NULL"#).bind(token_hash(token)).fetch_optional(&state.pool).await?;
    if let Err(err) = verify_email_login_code(&state, token, &code).await {
        tracing::warn!(
            event = "auth.login.failed",
            user_id = row.as_ref().map(|u| u.id.as_str()).unwrap_or("unknown"),
            method = "email_2fa",
            reason = "invalid_code",
            "email 2fa verification failed"
        );
        return Err(err);
    }
    let user = row.ok_or_else(|| AppError::Unauthorized("Invalid or expired code".into()))?;
    if user.lockdown_at.is_some() || user.deleted_at.is_some() {
        tracing::warn!(
            event = "auth.login.failed",
            user_id = %user.id,
            method = "email_2fa",
            reason = "account_locked_or_deleted",
            "email 2fa rejected for locked or deleted account"
        );
        return Err(AppError::Unauthorized(
            "This account is locked down. Lift it from a device that's still signed in.".into(),
        ));
    }
    let (result, cookie) = issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
    tracing::info!(
        event = "auth.login.ok",
        user_id = %user.id,
        method = "email_2fa",
        "user signed in"
    );
    Ok((jar.add(cookie), Json(result)))
}

async fn resend_email_2fa(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "email-2fa:resend", &ip, rate_limit::EMAIL_PER_IP).await?;
    let token = body
        .get("loginToken")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !token.is_empty() {
        if let Some(user) = sqlx::query_as::<_, UserRow>(r#"SELECT u.* FROM "User" u JOIN "EmailLoginCode" c ON c."userId" = u.id WHERE c."loginTokenHash" = $1 AND c."usedAt" IS NULL AND c."expiresAt" > now()"#).bind(token_hash(token)).fetch_optional(&state.pool).await? {
            issue_email_login_code(&state, &user, token).await?;
        }
    }
    Ok(Json(json!({ "ok": true })))
}

async fn signup(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    _headers: axum::http::HeaderMap,
    _jar: CookieJar,
    Json(body): Json<Value>,
) -> AppResult<impl IntoResponse> {
    rate_limit::check(&state, "signup", &ip, rate_limit::SIGNUP_PER_IP).await?;
    verify_recaptcha(
        &state.config,
        body.get("recaptchaToken").and_then(Value::as_str),
        &ip,
    )
    .await?;

    let email = body
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let username = body
        .get("username")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let password = body
        .get("password")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let display_name = body
        .get("displayName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|d| !d.is_empty());

    if !valid_email(&email) || email.chars().any(char::is_whitespace) {
        return Err(bad_request("Enter a valid email address"));
    }
    if !valid_username(&username) {
        return Err(bad_request(
            "Username must be 2-32 lowercase letters, numbers, underscores, or dots",
        ));
    }
    if password.len() < 8 {
        return Err(bad_request("Password must be at least 8 characters"));
    }
    if password.len() > 200 {
        return Err(bad_request("Password is too long"));
    }
    if display_name.is_some_and(|d| d.chars().count() > 64) {
        return Err(bad_request("Display name must be at most 64 characters"));
    }

    let email_taken: Option<String> =
        sqlx::query_scalar(r#"SELECT id FROM "User" WHERE lower(email) = lower($1)"#)
            .bind(&email)
            .fetch_optional(&state.pool)
            .await?;
    if email_taken.is_some() {
        return Err(AppError::Conflict("Email already in use".into()));
    }
    let username_taken: Option<String> =
        sqlx::query_scalar(r#"SELECT id FROM "User" WHERE lower(username) = lower($1)"#)
            .bind(&username)
            .fetch_optional(&state.pool)
            .await?;
    if username_taken.is_some() {
        return Err(AppError::Conflict("Username already taken".into()));
    }

    let hash = hash_password(password)?;
    let badges = badge::initial_badges();
    let user: UserRow = sqlx::query_as(
        r#"INSERT INTO "User" (id, email, username, "displayName", "passwordHash", badges, "updatedAt")
           VALUES ($1, $2, $3, $4, $5, $6, now()) RETURNING *"#,
    )
    .bind(cuid())
    .bind(&email)
    .bind(&username)
    .bind(display_name.unwrap_or(&username))
    .bind(&hash)
    .bind(&badges)
    .fetch_one(&state.pool)
    .await?;

    issue_email_verification(&state, &user).await?;
    tracing::info!(
        event = "auth.register.ok",
        user_id = %user.id,
        "user registered"
    );
    Ok((
        StatusCode::CREATED,
        Json(json!({ "emailVerificationRequired": true })),
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LoginIdentifier {
    Email(String),
    Username(String),
}

fn parse_login_identifier(raw: &str) -> Option<LoginIdentifier> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    if trimmed.contains('@') && !trimmed.starts_with('@') {
        let lower = trimmed.to_lowercase();
        if valid_email(&lower) {
            return Some(LoginIdentifier::Email(lower));
        }
        return None;
    }
    let handle = trimmed.strip_prefix('@').unwrap_or(trimmed).to_lowercase();
    if valid_username(&handle) {
        return Some(LoginIdentifier::Username(handle));
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoginSecondFactor {
    None,
    Passkey,
    Totp,
    EmailCode,
}

fn decide_login_second_factor(
    review_bypass_2fa: bool,
    has_passkey: bool,
    totp_enabled: bool,
    skip_passkey: bool,
    lost_authenticator: bool,
) -> LoginSecondFactor {
    if review_bypass_2fa {
        return LoginSecondFactor::None;
    }
    if !skip_passkey && has_passkey {
        return LoginSecondFactor::Passkey;
    }
    if totp_enabled && !lost_authenticator {
        return LoginSecondFactor::Totp;
    }
    if (totp_enabled && lost_authenticator) || (skip_passkey && has_passkey) {
        return LoginSecondFactor::EmailCode;
    }
    LoginSecondFactor::None
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    Json(body): Json<Value>,
) -> AppResult<(CookieJar, Json<Value>)> {
    rate_limit::check(&state, "login", &ip, rate_limit::LOGIN_PER_IP).await?;

    let raw_identifier = body
        .get("email")
        .or_else(|| body.get("identifier"))
        .or_else(|| body.get("username"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let password = body
        .get("password")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(identifier) = parse_login_identifier(raw_identifier) else {
        tracing::warn!(
            event = "auth.login.failed",
            reason = "invalid_input",
            "login rejected due to invalid identifier"
        );
        return Err(bad_request("Enter a valid email or username"));
    };
    if password.is_empty() {
        tracing::warn!(
            event = "auth.login.failed",
            reason = "invalid_input",
            "login rejected due to empty password"
        );
        return Err(bad_request("Enter your password"));
    }

    let (identifier_kind, user): (&str, Option<UserRow>) = match &identifier {
        LoginIdentifier::Email(email) => (
            "email",
            sqlx::query_as(r#"SELECT * FROM "User" WHERE lower(email) = lower($1)"#)
                .bind(email)
                .fetch_optional(&state.pool)
                .await?,
        ),
        LoginIdentifier::Username(username) => (
            "username",
            sqlx::query_as(r#"SELECT * FROM "User" WHERE lower(username) = lower($1)"#)
                .bind(username)
                .fetch_optional(&state.pool)
                .await?,
        ),
    };

    if let Some(u) = &user {
        rate_limit::peek(
            &state,
            "login:fail",
            &u.id,
            rate_limit::LOGIN_FAILURES_PER_ACCOUNT,
        )
        .await?;
        if captcha_required(
            rate_limit::current(
                &state,
                "login:fail",
                &u.id,
                rate_limit::LOGIN_FAILURES_PER_ACCOUNT,
            )
            .await,
        ) {
            verify_recaptcha(
                &state.config,
                body.get("recaptchaToken").and_then(Value::as_str),
                &ip,
            )
            .await?;
        }
    }

    let valid = match &user {
        Some(u) if u.deleted_at.is_none() => match &u.password_hash {
            Some(h) => verify_password(h, password),
            None => false,
        },
        _ => false,
    };
    if !valid {
        if let Some(u) = &user {
            record_login_failure(&state, &u.id).await;
        }
        tracing::warn!(
            event = "auth.login.failed",
            user_id = user.as_ref().map(|u| u.id.as_str()).unwrap_or("unknown"),
            identifier_kind,
            reason = "invalid_credentials",
            "login failed"
        );
        return Err(AppError::Unauthorized(
            "Invalid email, username, or password".into(),
        ));
    }

    let user = user.unwrap();

    if user.lockdown_at.is_some() {
        tracing::warn!(
            event = "auth.login.failed",
            user_id = %user.id,
            reason = "account_locked",
            "login blocked by account lockdown"
        );
        return Err(AppError::Unauthorized(
            "This account is locked down. Lift it from a device that's still signed in.".into(),
        ));
    }
    if user.email_verified_at.is_none() {
        tracing::warn!(
            event = "auth.login.failed",
            user_id = %user.id,
            reason = "email_unverified",
            "login blocked until email is verified"
        );
        return Err(AppError::Unauthorized(
            "Verify your email before signing in".into(),
        ));
    }

    let skip_passkey = body
        .get("skipPasskey")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let lost_authenticator = body
        .get("lostAuthenticator")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let has_passkey = !user.review_bypass_2fa && passkey::count(&state, &user.id).await? > 0;

    match decide_login_second_factor(
        user.review_bypass_2fa,
        has_passkey,
        user.totp_enabled,
        skip_passkey,
        lost_authenticator,
    ) {
        LoginSecondFactor::None => {
            reset_login_failures(&state, &user.id).await;
            let (result, cookie) =
                issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
            tracing::info!(
                event = "auth.login.ok",
                user_id = %user.id,
                method = "password",
                identifier_kind,
                "user signed in"
            );
            Ok((jar.add(cookie), Json(result)))
        }
        LoginSecondFactor::Passkey => {
            let (challenge, ceremony) = passkey::start_known(&state, &user.id).await?;
            tracing::info!(
                event = "auth.login.2fa_challenge",
                user_id = %user.id,
                factor = "passkey",
                "second factor challenge issued"
            );
            Ok((
                jar,
                Json(json!({
                    "passkeyRequired": true,
                    "challenge": challenge,
                    "ceremonyToken": ceremony,
                })),
            ))
        }
        LoginSecondFactor::Totp => {
            let code = body
                .get("totpCode")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim();
            if code.is_empty() {
                tracing::info!(
                    event = "auth.login.2fa_challenge",
                    user_id = %user.id,
                    factor = "totp",
                    "second factor challenge issued"
                );
                return Err(AppError::TwoFactorRequired(
                    "Enter the code from your authenticator app".into(),
                ));
            }
            let secret = user.totp_secret.as_deref().unwrap_or_default();
            let totp_ok = if secret.is_empty() {
                false
            } else {
                totp::verify_code(secret, &user.email, code)?
            };
            let ok = totp_ok || totp::consume_backup_code(&state, &user.id, code).await?;
            if !ok {
                record_login_failure(&state, &user.id).await;
                tracing::warn!(
                    event = "auth.login.failed",
                    user_id = %user.id,
                    method = "totp",
                    reason = "invalid_totp",
                    "invalid authenticator code"
                );
                return Err(AppError::TwoFactorRequired(
                    "That code isn't right. Try the current one.".into(),
                ));
            }
            reset_login_failures(&state, &user.id).await;
            let (result, cookie) =
                issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
            tracing::info!(
                event = "auth.login.ok",
                user_id = %user.id,
                method = "totp",
                identifier_kind,
                "user signed in"
            );
            Ok((jar.add(cookie), Json(result)))
        }
        LoginSecondFactor::EmailCode => {
            reset_login_failures(&state, &user.id).await;
            let login_token = random_token();
            issue_email_login_code(&state, &user, &login_token).await?;
            tracing::info!(
                event = "auth.login.2fa_challenge",
                user_id = %user.id,
                factor = "email_code",
                "second factor challenge issued"
            );
            Ok((
                jar,
                Json(json!({ "email2faRequired": true, "loginToken": login_token })),
            ))
        }
    }
}

async fn passkey_start(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "passkey", &ip, rate_limit::LOGIN_PER_IP).await?;
    let (challenge, token) = passkey::start_discoverable(&state).await?;
    Ok(Json(
        json!({ "challenge": challenge, "ceremonyToken": token }),
    ))
}

async fn passkey_finish(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    Json(body): Json<Value>,
) -> AppResult<impl IntoResponse> {
    rate_limit::check(&state, "passkey", &ip, rate_limit::LOGIN_PER_IP).await?;
    let token = body
        .get("ceremonyToken")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let response = serde_json::from_value(
        body.get("response")
            .cloned()
            .ok_or_else(|| bad_request("Invalid input"))?,
    )
    .map_err(|_| bad_request("That passkey couldn't be read"))?;

    let user = match passkey::finish_authentication(&state, token, response).await {
        Ok(u) => u,
        Err(err) => {
            tracing::warn!(
                event = "auth.login.failed",
                method = "passkey",
                reason = "passkey_rejected",
                "passkey authentication failed"
            );
            return Err(err);
        }
    };

    if user.lockdown_at.is_some() {
        tracing::warn!(
            event = "auth.login.failed",
            user_id = %user.id,
            method = "passkey",
            reason = "account_locked",
            "passkey login blocked by lockdown"
        );
        return Err(AppError::Unauthorized(
            "This account is locked down. Lift it from a device that's still signed in.".into(),
        ));
    }
    if user.email_verified_at.is_none() {
        tracing::warn!(
            event = "auth.login.failed",
            user_id = %user.id,
            method = "passkey",
            reason = "email_unverified",
            "passkey login blocked until email verified"
        );
        return Err(AppError::Unauthorized(
            "Verify your email before signing in".into(),
        ));
    }

    reset_login_failures(&state, &user.id).await;
    let (result, cookie) = issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
    tracing::info!(
        event = "auth.login.ok",
        user_id = %user.id,
        method = "passkey",
        "user signed in"
    );
    Ok((jar.add(cookie), Json(result)))
}

async fn reset_login_failures(state: &AppState, user_id: &str) {
    rate_limit::reset(
        state,
        "login:fail",
        user_id,
        rate_limit::LOGIN_FAILURES_PER_ACCOUNT,
    )
    .await;
}

async fn record_login_failure(state: &AppState, user_id: &str) {
    rate_limit::record(
        state,
        "login:fail",
        user_id,
        rate_limit::LOGIN_FAILURES_PER_ACCOUNT,
    )
    .await;
}

async fn refresh(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
) -> Result<(CookieJar, Json<Value>), AppError> {
    rate_limit::check(&state, "refresh", &ip, rate_limit::REFRESH_PER_IP).await?;

    let token = match jar.get(REFRESH_COOKIE).map(|c| c.value().to_string()) {
        Some(t) if !t.is_empty() => t,
        _ => {
            tracing::warn!(
                event = "auth.refresh.failed",
                reason = "missing_cookie",
                "refresh rejected"
            );
            return Err(AppError::Unauthorized("No refresh token".into()));
        }
    };

    let claims = match verify_refresh_token(&state.config, &token) {
        Ok(c) => c,
        Err(_) => {
            tracing::warn!(
                event = "auth.refresh.failed",
                reason = "invalid_jwt",
                "refresh rejected"
            );
            return Err(AppError::Unauthorized("Invalid refresh token".into()));
        }
    };

    let session = read_session(&state, &claims.jti)
        .await?
        .filter(|s| s.user_id == claims.sub);
    let Some(session) = session else {
        tracing::warn!(
            event = "auth.refresh.failed",
            user_id = %claims.sub,
            reason = "expired_or_revoked",
            "refresh rejected"
        );
        return Err(AppError::Unauthorized(
            "Refresh token expired or revoked".into(),
        ));
    };

    let user: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(&claims.sub)
        .fetch_optional(&state.pool)
        .await?;
    let Some(user) = user else {
        tracing::warn!(
            event = "auth.refresh.failed",
            user_id = %claims.sub,
            reason = "user_missing",
            "refresh rejected"
        );
        return Err(AppError::Unauthorized("User no longer exists".into()));
    };
    if user.deleted_at.is_some() {
        let _ = revoke_session_chain(&state, &claims.jti, &claims.sub).await;
        tracing::warn!(
            event = "auth.refresh.failed",
            user_id = %user.id,
            reason = "user_deleted",
            "refresh rejected"
        );
        return Err(AppError::Unauthorized("Account is no longer active".into()));
    }

    if let Some(ref successor) = session.rotated_to {
        let successor_live = is_refresh_token_valid(&state, successor, &claims.sub).await?;
        let now = Utc::now().timestamp();
        match classify_rotated_replay(
            session.rotated_at,
            now,
            successor_live,
            ROTATED_GRACE_SECONDS,
        ) {
            RefreshReplayDecision::AllowGraceReplay => {
                let exp = session
                    .successor_exp
                    .unwrap_or_else(|| now + state.config.refresh_ttl_seconds);
                let refresh = sign_refresh_token_for_exp(&state.config, &user.id, successor, exp)?;
                let (result, cookie) = session_response(&state, &user, refresh)?;
                tracing::info!(
                    event = "auth.refresh.ok",
                    user_id = %user.id,
                    replayed = true,
                    "session refreshed within grace window"
                );
                return Ok((jar.add(cookie), Json(result)));
            }
            RefreshReplayDecision::RevokeTheft => {
                let _ = revoke_session_chain(&state, &claims.jti, &claims.sub).await;
                tracing::warn!(
                    event = "auth.refresh.failed",
                    user_id = %user.id,
                    reason = "token_reuse_detected",
                    "superseded refresh token replayed outside grace window; session chain revoked"
                );
                return Err(AppError::Unauthorized(
                    "Refresh token expired or revoked".into(),
                ));
            }
        }
    }

    match claim_refresh_rotation(&state, &claims.jti).await? {
        RotationClaimResult::Won(claim) => {
            let device = DeviceInfo::new(&headers, &ip).inheriting(session.created_at);
            register_refresh_token(
                &state,
                &claim.successor,
                &user.id,
                device.user_agent,
                device.ip,
                device.created_at,
            )
            .await?;
            mark_refresh_token_rotated(
                &state,
                &claims.jti,
                &claims.sub,
                &claim.successor,
                claim.rotated_at,
                claim.successor_exp,
            )
            .await?;
            let refresh = sign_refresh_token_for_exp(
                &state.config,
                &user.id,
                &claim.successor,
                claim.successor_exp,
            )?;
            let (result, cookie) = session_response(&state, &user, refresh)?;
            tracing::info!(
                event = "auth.refresh.ok",
                user_id = %user.id,
                replayed = false,
                "session refreshed"
            );
            Ok((jar.add(cookie), Json(result)))
        }
        RotationClaimResult::Lost(claim) => {
            let refresh = sign_refresh_token_for_exp(
                &state.config,
                &user.id,
                &claim.successor,
                claim.successor_exp,
            )?;
            let (result, cookie) = session_response(&state, &user, refresh)?;
            tracing::info!(
                event = "auth.refresh.ok",
                user_id = %user.id,
                replayed = true,
                "concurrent session refresh coalesced"
            );
            Ok((jar.add(cookie), Json(result)))
        }
    }
}

async fn logout(State(state): State<AppState>, jar: CookieJar) -> AppResult<impl IntoResponse> {
    if let Some(token) = jar.get(REFRESH_COOKIE).map(|c| c.value().to_string()) {
        if let Ok(claims) = verify_refresh_token(&state.config, &token) {
            let _ = revoke_session_chain(&state, &claims.jti, &claims.sub).await;
            let _ = crate::auth::bump_access_epoch(&state, &claims.sub).await;
            tracing::info!(
                event = "auth.logout",
                user_id = %claims.sub,
                "user signed out"
            );
        }
    }
    Ok((jar.add(clear_refresh_cookie()), Json(json!({ "ok": true }))))
}

async fn get_me(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<SelfUserDto>> {
    let row: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(&user.user_id)
        .fetch_optional(&state.pool)
        .await?;
    let row = row.ok_or_else(|| AppError::NotFound("User not found".into()))?;
    Ok(Json(to_self_user(&row)))
}

async fn patch_me(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<Value>,
) -> AppResult<Json<SelfUserDto>> {
    let mut patch = user::UserPatch::default();
    let obj = body
        .as_object()
        .ok_or_else(|| bad_request("Invalid input"))?;
    if obj.is_empty() {
        return Err(bad_request("No fields to update"));
    }
    if let Some(v) = obj.get("username") {
        let u = v.as_str().ok_or_else(|| bad_request("Invalid input"))?;
        if !valid_username(u) {
            return Err(bad_request("Invalid input"));
        }
        patch.username = Some(u.to_string());
    }
    if let Some(v) = obj.get("displayName") {
        let d = v.as_str().ok_or_else(|| bad_request("Invalid input"))?;
        if d.is_empty() || d.len() > 64 {
            return Err(bad_request("Invalid input"));
        }
        patch.display_name = Some(d.to_string());
    }
    if let Some(v) = obj.get("avatarUrl") {
        patch.avatar_url = Some(match v {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("status") {
        let s = v.as_str().ok_or_else(|| bad_request("Invalid input"))?;
        if !matches!(s, "online" | "idle" | "dnd" | "offline") {
            return Err(bad_request("Invalid input"));
        }
        patch.status = Some(s.to_string());
    }
    if let Some(v) = obj.get("bio") {
        patch.bio = Some(match v {
            Value::Null => None,
            Value::String(s) if s.len() <= 4000 => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("appIconUrl") {
        patch.app_icon_url = Some(match v {
            Value::Null => None,
            Value::String(s) if s.is_empty() => None,
            Value::String(s) => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("bannerUrl") {
        patch.banner_url = Some(match v {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("accentColor") {
        patch.accent_color = Some(match v {
            Value::Null => None,
            Value::Number(n) => {
                let c = n.as_i64().ok_or_else(|| bad_request("Invalid input"))?;
                if !(0..=0xFFFFFF).contains(&c) {
                    return Err(bad_request("Invalid input"));
                }
                Some(c as i32)
            }
            _ => return Err(bad_request("Invalid input")),
        });
    }
    for (key, slot) in [
        ("nameColor", &mut patch.name_color),
        ("nameColorEnd", &mut patch.name_color_end),
    ] {
        let Some(v) = obj.get(key) else { continue };
        *slot = Some(match v {
            Value::Null => None,
            Value::Number(n) => {
                let c = n.as_i64().ok_or_else(|| bad_request("Invalid input"))?;
                if !(0..=0xFFFFFF).contains(&c) {
                    return Err(bad_request("Invalid input"));
                }
                Some(c as i32)
            }
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("nameFont") {
        patch.name_font = Some(match v {
            Value::Null => None,
            Value::String(s) if s.is_empty() => None,
            Value::String(s) if state.name_fonts.has(s) => Some(s.clone()),
            _ => return Err(bad_request("Unknown name font")),
        });
    }
    if let Some(v) = obj.get("pronouns") {
        patch.pronouns = Some(match v {
            Value::Null => None,
            Value::String(s) if s.len() <= 40 => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("customCss") {
        patch.custom_css = Some(match v {
            Value::Null => None,
            Value::String(s) if s.len() <= 100_000 => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("profileCss") {
        patch.profile_css = Some(match v {
            Value::Null => None,
            Value::String(s) if s.len() <= 100_000 => Some(s.clone()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    if let Some(v) = obj.get("profileWidgets") {
        patch.profile_widgets = Some(profile_widget::validate_widgets(&state.widgets, v)?);
    }
    if let Some(v) = obj.get("dmPrivacy") {
        let s = v.as_str().ok_or_else(|| bad_request("Invalid input"))?;
        if !matches!(s, "everyone" | "friends" | "none") {
            return Err(bad_request("Invalid input"));
        }
        patch.dm_privacy = Some(s.to_string());
    }
    if let Some(v) = obj.get("friendRequestPrivacy") {
        let s = v.as_str().ok_or_else(|| bad_request("Invalid input"))?;
        if !matches!(s, "everyone" | "mutual" | "none") {
            return Err(bad_request("Invalid input"));
        }
        patch.friend_request_privacy = Some(s.to_string());
    }
    if let Some(v) = obj.get("typingIndicators") {
        patch.typing_indicators = Some(v.as_bool().ok_or_else(|| bad_request("Invalid input"))?);
    }
    if let Some(v) = obj.get("typingText") {
        patch.typing_text = Some(match v {
            Value::Null => None,
            Value::String(s) if s.trim().is_empty() => None,
            Value::String(s) if s.trim().chars().count() <= 20 => Some(s.trim().to_string()),
            _ => return Err(bad_request("Invalid input")),
        });
    }
    for (key, field) in [
        ("notifyFriendRequests", 0usize),
        ("notifyFriendAccepted", 1),
        ("notifyFriendOnline", 2),
    ] {
        if let Some(v) = obj.get(key) {
            let b = v.as_bool().ok_or_else(|| bad_request("Invalid input"))?;
            match field {
                0 => patch.notify_friend_requests = Some(b),
                1 => patch.notify_friend_accepted = Some(b),
                _ => patch.notify_friend_online = Some(b),
            }
        }
    }
    if let Some(v) = obj.get("e2eeStrict") {
        patch.e2ee_strict = Some(v.as_bool().ok_or_else(|| bad_request("Invalid input"))?);
    }
    if let Some(v) = obj.get("gameActivity") {
        patch.game_activity = Some(v.as_bool().ok_or_else(|| bad_request("Invalid input"))?);
    }
    if let Some(v) = obj.get("communityTagServerId") {
        match v {
            Value::Null => {
                patch.community_tag_server_id = Some(None);
                patch.community_tag = Some(None);
            }
            Value::String(s) if s.trim().is_empty() => {
                patch.community_tag_server_id = Some(None);
                patch.community_tag = Some(None);
            }
            Value::String(sid) => {
                if !membership::is_server_member(&state, sid, &user.user_id).await? {
                    return Err(AppError::Permission(
                        "You are not a member of this server".into(),
                    ));
                }
                let srv = server::get_server(&state, sid)
                    .await?
                    .ok_or_else(|| AppError::NotFound("Server not found".into()))?;
                let tag = srv.community_tag.as_deref().ok_or_else(|| {
                    bad_request("This server does not have a community tag")
                })?;
                let tag_json = server::build_community_tag_json(
                    &srv.id,
                    &srv.name,
                    tag,
                    srv.community_tag_icon.as_deref(),
                    srv.community_tag_color,
                );
                patch.community_tag_server_id = Some(Some(srv.id));
                patch.community_tag = Some(Some(tag_json));
            }
            _ => return Err(bad_request("Invalid input")),
        }
    }
    let disabling_game_activity = patch.game_activity == Some(false);

    let updated = user::update_profile(&state, &user.user_id, patch).await?;

    if disabling_game_activity {
        let game = presence::set_activity(&state, &user.user_id, "game", None).await?;
        let rich = crate::services::rich_presence::clear(&state, &user.user_id).await?;
        if game || rich {
            let status = presence::get_status(&state, &user.user_id).await?;
            crate::socket::broadcast_presence(state.io(), &state, &user.user_id, &status).await;
        }
    }

    let rooms = user::get_profile_audience_rooms(&state, &user.user_id).await?;
    let public = to_user(&updated);
    for room in rooms {
        let _ = state.io().to(room).emit("user:updated", &public).await;
    }

    Ok(Json(to_self_user(&updated)))
}

fn oauth_state_key(csrf: &str) -> String {
    format!("oauth:state:{csrf}")
}

fn oauth_desktop_key(desktop_state: &str) -> String {
    format!("oauth_desktop:{desktop_state}")
}

fn valid_opaque_state(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredOAuthState {
    provider: String,
    client: String,
    #[serde(default)]
    desktop_state: Option<String>,
}

fn parse_stored_oauth_state(raw: &str) -> Option<StoredOAuthState> {
    if let Ok(parsed) = serde_json::from_str::<StoredOAuthState>(raw) {
        return Some(parsed);
    }
    let (provider, client) = raw.split_once(':')?;
    Some(StoredOAuthState {
        provider: provider.to_string(),
        client: client.to_string(),
        desktop_state: None,
    })
}

async fn oauth_providers(State(state): State<AppState>) -> Json<Value> {
    Json(Value::Array(oauth::list_providers(&state.config)))
}

async fn oauth_desktop_start(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "oauth:start", &ip, rate_limit::OAUTH_START_PER_IP).await?;
    let provider = body
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if !oauth::is_oauth_provider(&provider) {
        return Err(AppError::NotFound("Unknown provider".into()));
    }
    if !oauth::is_provider_configured(&state.config, &provider) {
        return Err(bad_request("OAuth provider is not configured"));
    }
    let desktop_state = random_token();
    let mut con = state.rd();
    let _: () = con
        .set_ex(
            oauth_desktop_key(&desktop_state),
            json!({ "status": "pending" }).to_string(),
            OAUTH_DESKTOP_PENDING_TTL_SECS,
        )
        .await?;
    let url = format!(
        "{}/api/auth/oauth/{}?desktop_state={}",
        state.config.oauth_redirect_base.trim_end_matches('/'),
        provider,
        desktop_state
    );
    Ok(Json(json!({ "state": desktop_state, "url": url })))
}

async fn oauth_desktop_poll(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "oauth:desktop:poll", &ip, rate_limit::QR_POLL_PER_IP).await?;
    let desktop_state = params
        .get("state")
        .map(String::as_str)
        .unwrap_or_default()
        .trim();
    if !valid_opaque_state(desktop_state) {
        return Ok(Json(json!({ "status": "expired" })));
    }
    let key = oauth_desktop_key(desktop_state);
    let mut con = state.rd();
    let raw: Option<String> = con.get(&key).await?;
    let Some(raw) = raw else {
        return Ok(Json(json!({ "status": "expired" })));
    };
    let parsed: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!({ "status": "pending" }));
    if parsed.get("status").and_then(Value::as_str) == Some("pending") {
        return Ok(Json(json!({ "status": "pending" })));
    }
    let consumed: Option<String> = con.get_del(&key).await?;
    let Some(consumed) = consumed else {
        return Ok(Json(json!({ "status": "expired" })));
    };
    let out: Value = serde_json::from_str(&consumed).unwrap_or_else(|_| json!({ "status": "expired" }));
    Ok(Json(out))
}

fn desktop_oauth_html(title: &str, message: &str, ok: bool) -> Response {
    let accent = if ok { "#f97316" } else { "#ef4444" };
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#0a0a0c;color:#f4f4f5;font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif}}.card{{max-width:420px;padding:32px;border-radius:16px;background:#141418;border:1px solid #26262e;box-shadow:0 24px 64px rgba(0,0,0,.55);text-align:center}}.dot{{width:12px;height:12px;border-radius:999px;background:{accent};margin:0 auto 16px}}h1{{margin:0 0 10px;font-size:20px;font-weight:600}}p{{margin:0;color:#a1a1aa;font-size:14px;line-height:1.5}}</style></head><body><div class="card"><div class="dot"></div><h1>{title}</h1><p>{message}</p></div></body></html>"#
    );
    Html(html).into_response()
}

async fn finish_desktop_oauth(
    state: &AppState,
    desktop_state: &str,
    payload: Value,
    title: &str,
    message: &str,
    ok: bool,
) -> Response {
    let mut con = state.rd();
    let _: Result<(), _> = con
        .set_ex(
            oauth_desktop_key(desktop_state),
            payload.to_string(),
            OAUTH_DESKTOP_RESULT_TTL_SECS,
        )
        .await;
    desktop_oauth_html(title, message, ok)
}

async fn oauth_start(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(provider): Path<String>,
    Query(params): Query<std::collections::HashMap<String, String>>,
    jar: CookieJar,
) -> Result<(CookieJar, Response), AppError> {
    rate_limit::check(&state, "oauth:start", &ip, rate_limit::OAUTH_START_PER_IP).await?;

    let android = params.get("client").map(String::as_str) == Some(ANDROID_OAUTH_CLIENT);
    let desktop_state = params
        .get("desktop_state")
        .map(|s| s.trim().to_string())
        .filter(|s| valid_opaque_state(s));
    let client_kind = if desktop_state.is_some() {
        "desktop"
    } else if android {
        ANDROID_OAUTH_CLIENT
    } else {
        "web"
    };
    let origin = state.config.client_origin.trim_end_matches('/');

    if !oauth::is_oauth_provider(&provider) {
        return Err(AppError::NotFound("Unknown provider".into()));
    }
    if !oauth::is_provider_configured(&state.config, &provider) {
        tracing::warn!(
            event = "auth.oauth.failed",
            %provider,
            client = client_kind,
            reason = "not_configured",
            "oauth provider is not configured"
        );
        if let Some(ds) = desktop_state.as_deref() {
            let res = finish_desktop_oauth(
                &state,
                ds,
                json!({ "status": "error", "error": "oauth_not_configured" }),
                "Sign-in unavailable",
                "This OAuth provider is not configured on the server. You can close this tab.",
                false,
            )
            .await;
            return Ok((jar, res));
        }
        return Ok((
            jar,
            oauth_result_redirect(origin, android, "oauth_not_configured").into_response(),
        ));
    }
    let csrf = uuid::Uuid::new_v4().to_string();
    let stored = StoredOAuthState {
        provider: provider.clone(),
        client: client_kind.to_string(),
        desktop_state,
    };
    let encoded = serde_json::to_string(&stored)
        .map_err(|e| AppError::Internal(format!("oauth state serialize: {e}")))?;
    let mut con = state.rd();
    let _: () = con.set_ex(oauth_state_key(&csrf), encoded, 600).await?;

    let cookie = Cookie::build((OAUTH_STATE_COOKIE, csrf.clone()))
        .http_only(true)
        .secure(true)
        .same_site(SameSite::Lax)
        .path("/api/auth")
        .max_age(time::Duration::seconds(600))
        .build();
    let url = oauth::authorization_url(&state.config, &provider, &csrf);
    let jar = jar
        .remove(
            Cookie::build((OAUTH_CLIENT_COOKIE, ""))
                .http_only(true)
                .secure(true)
                .same_site(SameSite::Lax)
                .path("/api/auth"),
        )
        .add(cookie);
    let jar = if android {
        jar.add(
            Cookie::build((OAUTH_CLIENT_COOKIE, ANDROID_OAUTH_CLIENT))
                .http_only(true)
                .secure(true)
                .same_site(SameSite::Lax)
                .path("/api/auth")
                .max_age(time::Duration::seconds(600))
                .build(),
        )
    } else {
        jar
    };
    Ok((jar, Redirect::to(&url).into_response()))
}

fn oauth_result_redirect(origin: &str, android: bool, error: &str) -> Redirect {
    let origin = origin.trim_end_matches('/');
    if android {
        Redirect::to(&format!(
            "{origin}{ANDROID_OAUTH_REDIRECT_PATH}?error={error}"
        ))
    } else {
        Redirect::to(&format!("{origin}/login?error={error}"))
    }
}

async fn oauth_callback_get(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Query(params): Query<std::collections::HashMap<String, String>>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
) -> Result<(CookieJar, Response), AppError> {
    oauth_callback_inner(state, provider, params, ip, headers, jar, false).await
}

async fn oauth_callback_post(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    Form(params): Form<std::collections::HashMap<String, String>>,
) -> Result<(CookieJar, Response), AppError> {
    oauth_callback_inner(state, provider, params, ip, headers, jar, true).await
}

async fn oauth_callback_inner(
    state: AppState,
    provider: String,
    params: std::collections::HashMap<String, String>,
    ip: String,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    is_post: bool,
) -> Result<(CookieJar, Response), AppError> {
    if !oauth::is_oauth_provider(&provider) {
        return Err(AppError::NotFound("Unknown provider".into()));
    }
    let code = params.get("code");
    let recv_state = params.get("state");
    let expected = jar.get(OAUTH_STATE_COOKIE).map(|c| c.value().to_string());
    let mut android =
        jar.get(OAUTH_CLIENT_COOKIE).map(Cookie::value) == Some(ANDROID_OAUTH_CLIENT);
    let jar = jar
        .remove(
            Cookie::build((OAUTH_STATE_COOKIE, ""))
                .http_only(true)
                .secure(true)
                .same_site(SameSite::Lax)
                .path("/api/auth"),
        )
        .remove(
            Cookie::build((OAUTH_CLIENT_COOKIE, ""))
                .http_only(true)
                .secure(true)
                .same_site(SameSite::Lax)
                .path("/api/auth"),
        );

    let origin = state.config.client_origin.trim_end_matches('/');

    let stored_state: Option<StoredOAuthState> = match recv_state {
        Some(s) if !s.is_empty() => {
            let mut con = state.rd();
            let raw: Option<String> = con.get_del(oauth_state_key(s)).await.ok().flatten();
            raw.as_deref().and_then(parse_stored_oauth_state)
        }
        _ => None,
    };
    let desktop_state = stored_state
        .as_ref()
        .and_then(|s| s.desktop_state.clone());
    if let Some(ref meta) = stored_state {
        if meta.client == ANDROID_OAUTH_CLIENT {
            android = true;
        }
    }
    let client_kind = if desktop_state.is_some() {
        "desktop"
    } else if android {
        ANDROID_OAUTH_CLIENT
    } else {
        "web"
    };

    let respond_err = |err_code: &'static str, msg: &'static str| {
        let state = state.clone();
        let desktop_state = desktop_state.clone();
        let origin = origin.to_string();
        async move {
            if let Some(ds) = desktop_state.as_deref() {
                finish_desktop_oauth(
                    &state,
                    ds,
                    json!({ "status": "error", "error": err_code }),
                    "Sign-in could not be completed",
                    msg,
                    false,
                )
                .await
            } else {
                oauth_result_redirect(&origin, android, err_code).into_response()
            }
        }
    };

    if params.get("error").map(String::as_str) == Some("access_denied") {
        tracing::info!(
            event = "auth.oauth.failed",
            %provider,
            client = client_kind,
            reason = "cancelled",
            "user cancelled oauth consent"
        );
        return Ok((
            jar,
            respond_err(
                "oauth_cancelled",
                "Sign-in was cancelled. You can close this tab and try again in OrangChat Desktop.",
            )
            .await,
        ));
    }

    let state_valid = if is_post {
        let cookie_ok = expected.as_ref().is_some_and(|e| recv_state.as_deref().is_some_and(|r| e == r));
        stored_state
            .as_ref()
            .is_some_and(|meta| meta.provider == provider)
            && cookie_ok
    } else {
        let provider_matches = stored_state
            .as_ref()
            .is_none_or(|meta| meta.provider == provider);
        recv_state.is_some()
            && expected.is_some()
            && recv_state == expected.as_ref()
            && provider_matches
    };

    if code.is_none() || !state_valid {
        tracing::warn!(
            event = "auth.oauth.failed",
            %provider,
            client = client_kind,
            reason = "state_mismatch",
            "oauth callback state check failed"
        );
        return Ok((
            jar,
            respond_err(
                "oauth_state",
                "Sign-in verification expired. Please try again from OrangChat Desktop.",
            )
            .await,
        ));
    }

    if !oauth::is_provider_configured(&state.config, &provider) {
        return Err(AppError::NotFound("Unknown provider".into()));
    }

    let apple_user_json = (is_post && provider == "apple")
        .then(|| params.get("user").map(String::as_str))
        .flatten();
    match oauth::exchange_code_for_profile(&state.config, &provider, code.unwrap(), apple_user_json)
        .await
    {
        Ok(profile) => match user::find_or_create_oauth_user(&state, &profile).await {
            Ok(user) => {
                if user.lockdown_at.is_some() || user.deleted_at.is_some() {
                    tracing::warn!(
                        event = "auth.oauth.failed",
                        user_id = %user.id,
                        %provider,
                        client = client_kind,
                        reason = "account_locked",
                        "oauth blocked for locked or deleted account"
                    );
                    return Ok((
                        jar,
                        respond_err(
                            "account_locked",
                            "This account is locked down. Lift it from a signed-in device.",
                        )
                        .await,
                    ));
                }
                if user.email_verified_at.is_none() {
                    let _ = issue_email_verification(&state, &user).await;
                    tracing::warn!(
                        event = "auth.oauth.failed",
                        user_id = %user.id,
                        %provider,
                        client = client_kind,
                        reason = "email_unverified",
                        "oauth blocked until email verified"
                    );
                    return Ok((
                        jar,
                        respond_err(
                            "email_unverified",
                            "Please verify your email address before signing in.",
                        )
                        .await,
                    ));
                }
                if user.totp_enabled {
                    let challenge_token = random_token();
                    let key = format!("oauth:2fa:{}", token_hash(&challenge_token));
                    let mut con = state.rd();
                    let stored: Result<(), _> = con
                        .set_ex(&key, &user.id, OAUTH_2FA_TTL_SECS)
                        .await;
                    if let Err(error) = stored {
                        tracing::warn!(
                            event = "auth.oauth.failed",
                            user_id = %user.id,
                            %provider,
                            client = client_kind,
                            %error,
                            reason = "oauth_2fa_store_failed",
                            "failed to store oauth 2fa challenge"
                        );
                        return Ok((
                            jar,
                            respond_err(
                                "oauth_failed",
                                "Sign-in failed. Please try again from OrangChat Desktop.",
                            )
                            .await,
                        ));
                    }
                    tracing::info!(
                        event = "auth.oauth.2fa_challenge",
                        user_id = %user.id,
                        %provider,
                        client = client_kind,
                        "oauth redirected to 2fa verification"
                    );
                    if let Some(ds) = desktop_state.as_deref() {
                        let res = finish_desktop_oauth(
                            &state,
                            ds,
                            json!({ "status": "2fa", "oauth2fa": challenge_token }),
                            "Signed in to OrangChat!",
                            "Signed in to OrangChat! Complete two-factor verification in OrangChat Desktop. You can close this tab.",
                            true,
                        )
                        .await;
                        return Ok((jar, res));
                    }
                    let target = if android {
                        format!("{origin}{ANDROID_OAUTH_REDIRECT_PATH}?oauth2fa={challenge_token}")
                    } else {
                        format!("{origin}/login?oauth2fa={challenge_token}")
                    };
                    return Ok((jar, Redirect::to(&target).into_response()));
                }
                if let Some(ds) = desktop_state.as_deref() {
                    let issued =
                        issue_session_parts(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
                    tracing::info!(
                        event = "auth.oauth.ok",
                        user_id = %user.id,
                        %provider,
                        client = client_kind,
                        "desktop oauth handoff approved"
                    );
                    let res = finish_desktop_oauth(
                        &state,
                        ds,
                        json!({
                            "status": "approved",
                            "accessToken": issued.access_token,
                            "refreshToken": issued.refresh_token,
                            "expiresIn": state.config.access_ttl_seconds,
                            "user": issued.user,
                        }),
                        "Signed in to OrangChat!",
                        "Signed in to OrangChat! You can close this tab and return to OrangChat Desktop.",
                        true,
                    )
                    .await;
                    return Ok((jar, res));
                }
                if android {
                    return match qr::grant(&state, &user.id).await {
                        Ok(token) => {
                            tracing::info!(
                                event = "auth.oauth.ok",
                                user_id = %user.id,
                                %provider,
                                client = client_kind,
                                "android oauth handoff granted"
                            );
                            Ok((
                                jar,
                                Redirect::to(&format!(
                                    "{origin}{ANDROID_OAUTH_REDIRECT_PATH}?token={token}"
                                ))
                                .into_response(),
                            ))
                        }
                        Err(error) => {
                            tracing::warn!(
                                event = "auth.oauth.failed",
                                user_id = %user.id,
                                %provider,
                                client = client_kind,
                                %error,
                                reason = "grant_failed",
                                "android oauth grant failed"
                            );
                            Ok((
                                jar,
                                oauth_result_redirect(origin, true, "oauth_failed").into_response(),
                            ))
                        }
                    };
                }
                let (_result, cookie) =
                    issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
                tracing::info!(
                    event = "auth.oauth.ok",
                    user_id = %user.id,
                    %provider,
                    client = client_kind,
                    "user signed in via oauth"
                );
                Ok((
                    jar.add(cookie),
                    Redirect::to(&format!("{origin}/auth/callback")).into_response(),
                ))
            }
            Err(error) => {
                tracing::warn!(
                    event = "auth.oauth.failed",
                    %provider,
                    client = client_kind,
                    %error,
                    reason = "user_lookup_failed",
                    "oauth user lookup/creation failed"
                );
                Ok((
                    jar,
                    respond_err(
                        "oauth_failed",
                        "Sign-in failed. Please try again from OrangChat Desktop.",
                    )
                    .await,
                ))
            }
        },
        Err(error) => {
            tracing::warn!(
                event = "auth.oauth.failed",
                %provider,
                client = client_kind,
                %error,
                reason = "code_exchange_failed",
                "oauth code exchange failed"
            );
            Ok((
                jar,
                respond_err(
                    "oauth_failed",
                    "Sign-in failed. Please try again from OrangChat Desktop.",
                )
                .await,
            ))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AuthApprovalRecord {
    approval_id: String,
    user_id: String,
    poll_token_hash: String,
    code: String,
    device: String,
    ip: Option<String>,
    status: String,
    created_at: String,
    expires_at: String,
    #[serde(default)]
    oauth2fa_key: Option<String>,
}

fn approval_key(approval_id: &str) -> String {
    format!("auth_approval:{approval_id}")
}

fn approval_user_set(user_id: &str) -> String {
    format!("auth_approval_user:{user_id}")
}

fn summarize_device(headers: &axum::http::HeaderMap, explicit: Option<&str>) -> String {
    if let Some(d) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return d.chars().take(120).collect();
    }
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(120).collect())
        .unwrap_or_else(|| "Unknown device".into())
}

async fn approval_request(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    rate_limit::check(&state, "2fa:approval", &ip, rate_limit::LOGIN_PER_IP).await?;

    let oauth2fa = body
        .get("oauth2fa")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (user, oauth2fa_key): (UserRow, Option<String>) = if let Some(token) = oauth2fa {
        if token.len() > 256 {
            return Err(AppError::Unauthorized("Sign-in session expired.".into()));
        }
        let key = format!("oauth:2fa:{}", token_hash(token));
        let mut con = state.rd();
        let user_id: Option<String> = con.get(&key).await?;
        let Some(user_id) = user_id else {
            return Err(AppError::Unauthorized("Sign-in session expired.".into()));
        };
        let row: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
            .bind(&user_id)
            .fetch_optional(&state.pool)
            .await?;
        let user = row.ok_or_else(|| AppError::Unauthorized("Account not found".into()))?;
        if user.deleted_at.is_some() || user.lockdown_at.is_some() {
            return Err(AppError::Unauthorized(
                "This account is locked down. Lift it from a device that's still signed in.".into(),
            ));
        }
        (user, Some(key))
    } else {
        let raw_identifier = body
            .get("identifier")
            .or_else(|| body.get("email"))
            .or_else(|| body.get("username"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let password = body
            .get("password")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(identifier) = parse_login_identifier(raw_identifier) else {
            return Err(bad_request("Enter a valid email or username"));
        };
        if password.is_empty() {
            return Err(bad_request("Enter your password"));
        }
        let user: Option<UserRow> = match &identifier {
            LoginIdentifier::Email(email) => {
                sqlx::query_as(r#"SELECT * FROM "User" WHERE lower(email) = lower($1)"#)
                    .bind(email)
                    .fetch_optional(&state.pool)
                    .await?
            }
            LoginIdentifier::Username(username) => {
                sqlx::query_as(r#"SELECT * FROM "User" WHERE lower(username) = lower($1)"#)
                    .bind(username)
                    .fetch_optional(&state.pool)
                    .await?
            }
        };
        if let Some(u) = &user {
            rate_limit::peek(
                &state,
                "login:fail",
                &u.id,
                rate_limit::LOGIN_FAILURES_PER_ACCOUNT,
            )
            .await?;
        }
        let valid = match &user {
            Some(u) if u.deleted_at.is_none() => match &u.password_hash {
                Some(h) => verify_password(h, password),
                None => false,
            },
            _ => false,
        };
        if !valid {
            if let Some(u) = &user {
                record_login_failure(&state, &u.id).await;
            }
            return Err(AppError::Unauthorized(
                "Invalid email, username, or password".into(),
            ));
        }
        let user = user.unwrap();
        if user.lockdown_at.is_some() {
            return Err(AppError::Unauthorized(
                "This account is locked down. Lift it from a device that's still signed in.".into(),
            ));
        }
        if user.email_verified_at.is_none() {
            return Err(AppError::Unauthorized(
                "Verify your email before signing in".into(),
            ));
        }
        let has_passkey = passkey::count(&state, &user.id).await? > 0;
        if !user.totp_enabled && !has_passkey {
            return Err(bad_request("Two-factor authentication is not enabled"));
        }
        (user, None)
    };

    rate_limit::check(&state, "2fa:approval:user", &user.id, rate_limit::TOTP_PER_USER).await?;

    let approval_id = uuid::Uuid::new_v4().to_string();
    let poll_token = random_token();
    let code = format!("{:02}", rand::random::<u8>() % 100);
    let device_info = DeviceInfo::new(&headers, &ip);
    let device = summarize_device(&headers, body.get("device").and_then(Value::as_str));
    let now = Utc::now();
    let created_at = now.to_rfc3339();
    let expires_at = (now + chrono::Duration::seconds(AUTH_APPROVAL_TTL_SECS as i64)).to_rfc3339();

    let record = AuthApprovalRecord {
        approval_id: approval_id.clone(),
        user_id: user.id.clone(),
        poll_token_hash: token_hash(&poll_token),
        code: code.clone(),
        device: device.clone(),
        ip: device_info.ip.clone(),
        status: "pending".into(),
        created_at: created_at.clone(),
        expires_at: expires_at.clone(),
        oauth2fa_key,
    };
    let encoded = serde_json::to_string(&record)
        .map_err(|e| AppError::Internal(format!("approval serialize: {e}")))?;

    let mut con = state.rd();
    let _: () = con
        .set_ex(approval_key(&approval_id), encoded, AUTH_APPROVAL_TTL_SECS)
        .await?;
    let user_key = approval_user_set(&user.id);
    let _: () = con.sadd(&user_key, &approval_id).await?;
    let _: () = con.expire(&user_key, AUTH_APPROVAL_TTL_SECS as i64).await?;

    if let Some(io) = state.try_io() {
        let _ = io.to(format!("user:{}", user.id)).emit(
            "auth:approval_request",
            &json!({
                "approvalId": approval_id,
                "code": code,
                "device": device,
                "ip": device_info.ip,
                "createdAt": created_at,
                "expiresAt": expires_at,
            }),
        )
        .await;
    }

    let push_state = state.clone();
    let push_user_id = user.id.clone();
    let push_tag = format!("approval:{approval_id}");
    let push_body = format!("Tap to approve sign-in (code {code}) from {device}");
    tokio::spawn(async move {
        crate::services::push::notify_security(
            &push_state,
            &push_user_id,
            &push_tag,
            "Sign-in request",
            &push_body,
            "/security",
        )
        .await;
    });

    Ok(Json(json!({
        "approvalId": approval_id,
        "pollToken": poll_token,
        "code": code,
        "expiresIn": AUTH_APPROVAL_TTL_SECS,
    })))
}

async fn approval_status(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    Path(approval_id): Path<String>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> AppResult<impl IntoResponse> {
    rate_limit::check(&state, "2fa:approval:poll", &ip, rate_limit::QR_POLL_PER_IP).await?;
    if !valid_opaque_state(&approval_id) {
        return Ok((jar, Json(json!({ "status": "expired" }))).into_response());
    }
    let poll_token = params
        .get("pollToken")
        .map(String::as_str)
        .unwrap_or_default()
        .trim();
    if poll_token.is_empty() {
        return Err(AppError::Unauthorized("Missing poll token".into()));
    }

    let key = approval_key(&approval_id);
    let mut con = state.rd();
    let raw: Option<String> = con.get(&key).await?;
    let Some(raw) = raw else {
        return Ok((jar, Json(json!({ "status": "expired" }))).into_response());
    };
    let Ok(record) = serde_json::from_str::<AuthApprovalRecord>(&raw) else {
        return Ok((jar, Json(json!({ "status": "expired" }))).into_response());
    };
    let supplied_hash = token_hash(poll_token);
    if !bool::from(
        supplied_hash
            .as_bytes()
            .ct_eq(record.poll_token_hash.as_bytes()),
    ) {
        return Err(AppError::Unauthorized("Invalid poll token".into()));
    }

    match record.status.as_str() {
        "pending" => Ok((jar, Json(json!({ "status": "pending" }))).into_response()),
        "denied" => {
            let _: Result<(), _> = con.del(&key).await;
            Ok((jar, Json(json!({ "status": "denied" }))).into_response())
        }
        "approved" => {
            let consumed: Option<String> = con.get_del(&key).await?;
            if consumed.is_none() {
                return Ok((jar, Json(json!({ "status": "expired" }))).into_response());
            }
            if let Some(ref oauth_key) = record.oauth2fa_key {
                let _: Result<(), _> = con.del(oauth_key).await;
            }
            let user: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
                .bind(&record.user_id)
                .fetch_optional(&state.pool)
                .await?;
            let Some(user) = user else {
                return Ok((jar, Json(json!({ "status": "expired" }))).into_response());
            };
            if user.lockdown_at.is_some() || user.deleted_at.is_some() {
                return Ok((jar, Json(json!({ "status": "denied" }))).into_response());
            }
            reset_login_failures(&state, &user.id).await;
            let issued = issue_session_parts(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
            tracing::info!(
                event = "auth.login.ok",
                user_id = %user.id,
                method = "mobile_approval",
                "user signed in via mobile approval"
            );
            Ok((
                jar.add(issued.cookie),
                Json(json!({
                    "status": "approved",
                    "accessToken": issued.access_token,
                    "refreshToken": issued.refresh_token,
                    "expiresIn": state.config.access_ttl_seconds,
                    "user": issued.user,
                    "tokens": {
                        "accessToken": issued.access_token,
                        "expiresIn": state.config.access_ttl_seconds,
                    },
                })),
            )
                .into_response())
        }
        _ => Ok((jar, Json(json!({ "status": "expired" }))).into_response()),
    }
}

async fn approval_pending(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Value>> {
    let user_key = approval_user_set(&user.user_id);
    let mut con = state.rd();
    let ids: Vec<String> = con.smembers(&user_key).await?;
    let mut pending: Vec<Value> = Vec::new();
    for id in ids {
        let raw: Option<String> = con.get(approval_key(&id)).await?;
        match raw.and_then(|r| serde_json::from_str::<AuthApprovalRecord>(&r).ok()) {
            Some(rec) if rec.user_id == user.user_id && rec.status == "pending" => {
                pending.push(json!({
                    "approvalId": rec.approval_id,
                    "code": rec.code,
                    "device": rec.device,
                    "ip": rec.ip,
                    "createdAt": rec.created_at,
                    "expiresAt": rec.expires_at,
                }));
            }
            _ => {
                let _: Result<(), _> = con.srem(&user_key, &id).await;
            }
        }
    }
    pending.sort_by(|a, b| {
        let a_ts = a.get("createdAt").and_then(Value::as_str).unwrap_or("");
        let b_ts = b.get("createdAt").and_then(Value::as_str).unwrap_or("");
        b_ts.cmp(a_ts)
    });
    Ok(Json(Value::Array(pending)))
}

async fn approval_respond(
    State(state): State<AppState>,
    user: AuthUser,
    Path(approval_id): Path<String>,
    Json(body): Json<Value>,
) -> AppResult<Json<Value>> {
    if !valid_opaque_state(&approval_id) {
        return Err(AppError::NotFound("Approval request expired".into()));
    }
    let approve = body
        .get("approve")
        .and_then(Value::as_bool)
        .ok_or_else(|| bad_request("Missing approve flag"))?;

    let key = approval_key(&approval_id);
    let mut con = state.rd();
    let raw: Option<String> = con.get(&key).await?;
    let Some(raw) = raw else {
        return Err(AppError::NotFound("Approval request expired".into()));
    };
    let mut record: AuthApprovalRecord = serde_json::from_str(&raw)
        .map_err(|_| AppError::NotFound("Approval request expired".into()))?;
    if record.user_id != user.user_id {
        return Err(AppError::Permission("Not your approval request".into()));
    }
    if record.status != "pending" {
        return Err(AppError::Conflict("Approval request already resolved".into()));
    }

    let ttl: i64 = con.ttl(&key).await.unwrap_or(60);
    if ttl <= 0 {
        return Err(AppError::NotFound("Approval request expired".into()));
    }

    record.status = if approve { "approved" } else { "denied" }.into();
    let encoded = serde_json::to_string(&record)
        .map_err(|e| AppError::Internal(format!("approval serialize: {e}")))?;
    let _: () = con.set_ex(&key, encoded, ttl.max(60) as u64).await?;
    let _: Result<(), _> = con
        .srem(approval_user_set(&user.user_id), &approval_id)
        .await;

    if let Some(io) = state.try_io() {
        let _ = io.to(format!("user:{}", user.user_id)).emit(
            "auth:approval_resolved",
            &json!({
                "approvalId": approval_id,
                "status": record.status,
            }),
        )
        .await;
    }

    Ok(Json(json!({ "ok": true, "status": record.status })))
}

async fn verify_oauth_2fa(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    jar: CookieJar,
    Json(body): Json<Value>,
) -> AppResult<impl IntoResponse> {
    rate_limit::check(&state, "2fa", &ip, rate_limit::LOGIN_PER_IP).await?;
    let token = body
        .get("token")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if token.is_empty() || token.len() > 256 {
        return Err(AppError::Unauthorized(
            "Sign-in session expired. Try signing in again.".into(),
        ));
    }

    let key = format!("oauth:2fa:{}", token_hash(token));
    let mut con = state.rd();
    let user_id: Option<String> = con.get(&key).await?;
    let Some(user_id) = user_id else {
        return Err(AppError::Unauthorized(
            "Sign-in session expired. Try signing in again.".into(),
        ));
    };

    rate_limit::check(&state, "2fa", &user_id, rate_limit::TOTP_PER_USER).await?;

    let user: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(&user_id)
        .fetch_optional(&state.pool)
        .await?;
    let Some(user) = user else {
        let _: Result<(), _> = con.del(&key).await;
        return Err(AppError::Unauthorized("Account not found".into()));
    };
    if user.deleted_at.is_some() || user.lockdown_at.is_some() {
        let _: Result<(), _> = con.del(&key).await;
        return Err(AppError::Permission(
            "This account is locked down. Lift it from a device that's still signed in.".into(),
        ));
    }

    let lost_authenticator = body
        .get("lostAuthenticator")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if lost_authenticator {
        let _: Result<(), _> = con.del(&key).await;
        let login_token = random_token();
        issue_email_login_code(&state, &user, &login_token).await?;
        tracing::info!(
            event = "auth.oauth.2fa_challenge",
            user_id = %user.id,
            factor = "email_code",
            "oauth 2fa fallback to email code"
        );
        return Ok((
            jar,
            Json(json!({ "email2faRequired": true, "loginToken": login_token })),
        ));
    }

    let code = body
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if code.is_empty() {
        return Err(AppError::TwoFactorRequired(
            "Enter the code from your authenticator app".into(),
        ));
    }

    let secret = user.totp_secret.as_deref().unwrap_or_default();
    let totp_ok = if secret.is_empty() {
        false
    } else {
        totp::verify_code(secret, &user.email, code)?
    };
    let ok = totp_ok || totp::consume_backup_code(&state, &user.id, code).await?;
    if !ok {
        tracing::warn!(
            event = "auth.oauth.failed",
            user_id = %user.id,
            reason = "invalid_totp",
            "invalid authenticator code during oauth 2fa"
        );
        return Err(AppError::TwoFactorRequired(
            "That code isn't right. Try the current one.".into(),
        ));
    }

    let _: Result<(), _> = con.del(&key).await;
    let (result, cookie) = issue_session(&state, &user, DeviceInfo::new(&headers, &ip)).await?;
    tracing::info!(
        event = "auth.oauth.ok",
        user_id = %user.id,
        method = "oauth_totp",
        "user signed in via oauth + 2fa"
    );
    Ok((jar.add(cookie), Json(result)))
}

#[cfg(test)]
mod login_second_factor_tests {
    use super::{
        decide_login_second_factor, parse_login_identifier, LoginIdentifier, LoginSecondFactor,
    };

    #[test]
    fn parses_and_normalizes_email_and_username_identifiers() {
        assert_eq!(
            parse_login_identifier("  Alice@Example.COM "),
            Some(LoginIdentifier::Email("alice@example.com".into()))
        );
        assert_eq!(
            parse_login_identifier("  Alice_01 "),
            Some(LoginIdentifier::Username("alice_01".into()))
        );
        assert_eq!(
            parse_login_identifier(" @Bob.Dev "),
            Some(LoginIdentifier::Username("bob.dev".into()))
        );
        assert_eq!(parse_login_identifier(""), None);
        assert_eq!(parse_login_identifier("   "), None);
        assert_eq!(parse_login_identifier("a"), None);
        assert_eq!(parse_login_identifier("user name@example.com"), None);
        assert_eq!(parse_login_identifier("not-an-email@"), None);
        assert_eq!(parse_login_identifier("bad handle!"), None);
    }

    #[test]
    fn no_2fa_configured_signs_in_directly() {
        assert_eq!(
            decide_login_second_factor(false, false, false, false, false),
            LoginSecondFactor::None,
        );
    }

    #[test]
    fn totp_enabled_requires_totp_unless_lost_authenticator() {
        assert_eq!(
            decide_login_second_factor(false, false, true, false, false),
            LoginSecondFactor::Totp,
        );
        assert_eq!(
            decide_login_second_factor(false, false, true, false, true),
            LoginSecondFactor::EmailCode,
        );
    }

    #[test]
    fn passkey_preferred_and_skippable_to_totp_or_email_code() {
        assert_eq!(
            decide_login_second_factor(false, true, false, false, false),
            LoginSecondFactor::Passkey,
        );
        assert_eq!(
            decide_login_second_factor(false, true, false, true, false),
            LoginSecondFactor::EmailCode,
        );
        assert_eq!(
            decide_login_second_factor(false, true, true, true, false),
            LoginSecondFactor::Totp,
        );
    }

    #[test]
    fn review_bypass_skips_second_factors() {
        assert_eq!(
            decide_login_second_factor(true, true, true, false, false),
            LoginSecondFactor::None,
        );
    }
}