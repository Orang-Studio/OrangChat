pub mod attachments;
pub mod auth;
pub mod bots;
pub mod channels;
pub mod connections;
pub mod diagnostics;
pub mod dms;
pub mod drafts;
pub mod e2ee;
pub mod emojis;
pub mod events;
pub mod friends;
pub mod i18n;
pub mod integrations;
pub mod profile_widgets;
pub mod link_previews;
pub mod media_proxy;
pub mod push;
pub mod reports;
pub mod roles;
pub mod security;
pub mod servers;
pub mod sounds;
pub mod updates;
pub mod uploads;
pub mod users;
pub mod vault;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::time::Instant;

use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use tower_http::cors::CorsLayer;

use crate::auth::verify_access_token_with_epoch;
use crate::error::AppError;
use crate::services::rate_limit;
use crate::services::update_policy;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerKind {
    User,
    Bot,
}

pub struct AuthUser {
    pub user_id: String,
    pub kind: CallerKind,
}

impl AuthUser {
    pub fn is_bot(&self) -> bool {
        self.kind == CallerKind::Bot
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("Missing access token".into()))?;

        if let Some(token) = header.strip_prefix("Bot ") {
            let bot_id = crate::services::bot::authenticate(state, token)
                .await?
                .ok_or_else(|| AppError::Unauthorized("Invalid bot token".into()))?;
            return Ok(AuthUser {
                user_id: bot_id,
                kind: CallerKind::Bot,
            });
        }

        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized("Missing access token".into()))?;
        let claims = verify_access_token_with_epoch(state, token).await?;
        let verified: Option<bool> =
            sqlx::query_scalar(r#"SELECT "emailVerifiedAt" IS NOT NULL FROM "User" WHERE id = $1"#)
                .bind(&claims.sub)
                .fetch_optional(&state.pool)
                .await?;
        if verified != Some(true) {
            return Err(AppError::Unauthorized(
                "Verify your email before accessing OrangChat".into(),
            ));
        }
        Ok(AuthUser {
            user_id: claims.sub,
            kind: CallerKind::User,
        })
    }
}

pub async fn deny_bots(req: Request, next: Next) -> Result<Response, AppError> {
    let presents_bot_token = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| h.starts_with("Bot "));

    if presents_bot_token {
        return Err(AppError::Permission("Bots cannot use this endpoint".into()));
    }
    Ok(next.run(req).await)
}

pub struct OptionalAuthUser(pub Option<String>);

impl FromRequestParts<AppState> for OptionalAuthUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(OptionalAuthUser(
            AuthUser::from_request_parts(parts, state)
                .await
                .ok()
                .map(|u| u.user_id),
        ))
    }
}

pub struct ClientIp(pub String);

fn client_ip(headers: &HeaderMap, peer: Option<&SocketAddr>, trusted_proxies: &[std::net::IpAddr]) -> String {
    let peer_ip = peer.map(|p| p.ip());
    let trusted = peer_ip.map(|ip| trusted_proxies.iter().any(|t| t == &ip)).unwrap_or(false);
    if trusted {
        if let Some(ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            let ip = ip.trim();
            if !ip.is_empty() {
                if let Ok(parsed) = ip.parse::<std::net::IpAddr>() {
                    return parsed.to_string();
                }
            }
        }
        if let Some(fwd) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(last) = fwd.rsplit(',').map(str::trim).find(|s| !s.is_empty()) {
                if let Ok(parsed) = last.parse::<std::net::IpAddr>() {
                    return parsed.to_string();
                }
            }
        }
    }
    peer_ip
        .map(|p| p.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0);
        Ok(ClientIp(client_ip(&parts.headers, peer.as_ref(), &state.config.trusted_proxies)))
    }
}

pub async fn require_supported_client(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    };
    let platform = header(updates::PLATFORM_HEADER);
    let version = header(updates::VERSION_HEADER);

    if let Some(policy) = state.config.update_policy.for_platform(platform) {
        if policy.severity_for(version) == update_policy::Severity::Required {
            return Err(AppError::UpgradeRequired {
                message: "This version of OrangChat is no longer supported. Please update."
                    .into(),
                latest: policy.latest.clone(),
            });
        }
    }
    Ok(next.run(req).await)
}

pub async fn api_rate_limit(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    rate_limit::check(&state, "api", &ip, rate_limit::API_PER_IP).await?;
    Ok(next.run(req).await)
}

pub async fn request_logging(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let started = Instant::now();
    let res = next.run(req).await;
    let status = res.status().as_u16();
    let latency_ms = started.elapsed().as_millis() as u64;

    if status >= 500 {
        tracing::error!(
            target: "orangchat::http",
            method = %method,
            path = %path,
            status,
            latency_ms,
            "http request failed"
        );
    } else if status >= 400 {
        tracing::warn!(
            target: "orangchat::http",
            method = %method,
            path = %path,
            status,
            latency_ms,
            "http client error"
        );
    } else if path.starts_with("/api/auth/") {
        tracing::info!(
            target: "orangchat::http",
            method = %method,
            path = %path,
            status,
            latency_ms,
            "auth request"
        );
    } else {
        tracing::debug!(
            target: "orangchat::http",
            method = %method,
            path = %path,
            status,
            latency_ms,
            "http request"
        );
    }

    res
}

pub fn cors_layer(state: &AppState) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(
            state
                .config
                .client_origin
                .parse::<HeaderValue>()
                .expect("valid CLIENT_ORIGIN"),
        )
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
        ])
        .expose_headers([
            axum::http::header::SET_COOKIE,
            axum::http::header::RETRY_AFTER,
        ])
}

pub fn router(state: AppState) -> Router {
    let humans_only = Router::new()
        .nest("/auth", auth::routes())
        .nest("/security", security::routes())
        .merge(connections::routes())
        .merge(drafts::routes())
        .merge(e2ee::routes())
        .merge(friends::routes())
        .merge(users::routes())
        .merge(push::routes())
        .merge(vault::routes())
        .route_layer(axum::middleware::from_fn(deny_bots));

    let api = Router::new()
        .route(
            "/",
            get(|| async { Json(json!({ "name": "orangchat-api", "version": "0.0.0" })) }),
        )
        .merge(humans_only)
        .merge(bots::routes())
        .merge(servers::routes())
        .merge(channels::routes())
        .merge(dms::routes())
        .merge(emojis::routes())
        .merge(events::routes())
        .merge(integrations::routes())
        .merge(link_previews::routes())
        .merge(media_proxy::routes())
        .merge(roles::routes())
        .merge(reports::routes())
        .merge(sounds::routes())
        .merge(uploads::routes())
        .merge(attachments::routes())
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            require_supported_client,
        ))
        .merge(updates::routes())
        .merge(diagnostics::routes())
        .merge(i18n::routes())
        .merge(profile_widgets::routes())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            api_rate_limit,
        ));

    Router::new()
        .route("/health", get(health))
        .nest("/api", api)
        .layer(axum::middleware::from_fn(request_logging))
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let db_ok = sqlx::query("SELECT 1").execute(&state.pool).await.is_ok();
    let redis_ok = {
        let mut con = state.rd();
        redis::cmd("PING")
            .query_async::<String>(&mut con)
            .await
            .is_ok()
    };
    let ok = db_ok && redis_ok;
    Json(json!({
        "status": if ok { "ok" } else { "degraded" },
        "db": if db_ok { "up" } else { "down" },
        "redis": if redis_ok { "up" } else { "down" },
        "uptime": crate::uptime_seconds(),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub fn valid_email(s: &str) -> bool {
    let parts: Vec<&str> = s.split('@').collect();
    parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.') && !parts[1].starts_with('.')
}

pub fn valid_username(s: &str) -> bool {
    s.len() >= 2
        && s.len() <= 32
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
}

pub fn bad_request(msg: &str) -> AppError {
    AppError::BadRequest(msg.into())
}

#[cfg(test)]
mod deny_bots_tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request as HttpRequest, StatusCode};
    use tower::ServiceExt;

    fn guarded_route() -> Router {
        Router::new()
            .route("/login", axum::routing::post(|| async { "ok" }))
            .route_layer(axum::middleware::from_fn(deny_bots))
    }

    async fn status_with_auth(header: Option<&str>) -> StatusCode {
        let mut req = HttpRequest::builder().method("POST").uri("/login");
        if let Some(value) = header {
            req = req.header(axum::http::header::AUTHORIZATION, value);
        }
        guarded_route()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn an_anonymous_caller_is_not_challenged() {
        assert_eq!(status_with_auth(None).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn a_signed_in_person_passes_through() {
        assert_eq!(
            status_with_auth(Some("Bearer some.jwt.value")).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn a_bot_token_is_refused() {
        assert_eq!(
            status_with_auth(Some("Bot abc.def")).await,
            StatusCode::FORBIDDEN
        );
    }
}

#[cfg(test)]
mod client_ip_tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    fn peer() -> SocketAddr {
        "10.0.0.9:5000".parse().unwrap()
    }

    #[test]
    fn ignores_headers_when_untrusted() {
        let h = headers(&[("x-real-ip", "1.2.3.4"), ("x-forwarded-for", "9.9.9.9")]);
        assert_eq!(client_ip(&h, Some(&peer()), &[]), "10.0.0.9");
    }

    #[test]
    fn trusts_headers_from_trusted_proxy() {
        let h = headers(&[("x-real-ip", "1.2.3.4"), ("x-forwarded-for", "9.9.9.9")]);
        let trusted = vec!["10.0.0.9".parse().unwrap()];
        assert_eq!(client_ip(&h, Some(&peer()), &trusted), "1.2.3.4");
    }

    #[test]
    fn trusted_proxy_uses_last_forwarded_for_entry() {
        let h = headers(&[("x-forwarded-for", "6.6.6.6, 1.2.3.4")]);
        let trusted = vec!["10.0.0.9".parse().unwrap()];
        assert_eq!(client_ip(&h, Some(&peer()), &trusted), "1.2.3.4");
    }

    #[test]
    fn rejects_garbage_headers_from_trusted_proxy() {
        let h = headers(&[("x-real-ip", "not-an-ip")]);
        let trusted = vec!["10.0.0.9".parse().unwrap()];
        assert_eq!(client_ip(&h, Some(&peer()), &trusted), "10.0.0.9");
    }

    #[test]
    fn falls_back_to_the_peer_address() {
        assert_eq!(client_ip(&headers(&[]), Some(&peer()), &[]), "10.0.0.9");
    }

    #[test]
    fn empty_headers_do_not_shadow_the_peer() {
        let h = headers(&[("x-real-ip", "  "), ("x-forwarded-for", "")]);
        assert_eq!(client_ip(&h, Some(&peer()), &[]), "10.0.0.9");
    }

    #[test]
    fn unknown_when_there_is_nothing_to_go_on() {
        assert_eq!(client_ip(&headers(&[]), None, &[]), "unknown");
    }
}