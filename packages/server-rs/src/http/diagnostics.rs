use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};
use crate::error::{AppError, AppResult};
use crate::http::uploads::{process_image, store_image};
use crate::http::{ClientIp, OptionalAuthUser};
use crate::ids::cuid;
use crate::services::{email, rate_limit};
use crate::state::AppState;
const MAX_SCREENSHOT: usize = 6 * 1024 * 1024;
const MAX_MESSAGE_CHARS: usize = 2_000;
const MAX_STACK_CHARS: usize = 20_000;
const MAX_DETAILS_CHARS: usize = 4_000;
const MAX_META_CHARS: usize = 120;
const KINDS: [&str; 3] = ["crash", "shake", "manual"];

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/diagnostics/reports",
        post(submit_report).layer(DefaultBodyLimit::max(MAX_SCREENSHOT + 1024 * 1024)),
    )
}

fn clip(value: String, max: usize) -> String {
    if value.chars().count() <= max {
        return value;
    }
    value.chars().take(max).collect()
}

fn optional(value: Option<String>, max: usize) -> Option<String> {
    value
        .map(|v| clip(v, max))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

async fn submit_report(
    State(state): State<AppState>,
    OptionalAuthUser(user_id): OptionalAuthUser,
    ClientIp(ip): ClientIp,
    mut multipart: Multipart,
) -> AppResult<Json<Value>> {
    rate_limit::check(
        &state,
        "diagnostics:report",
        user_id.as_deref().unwrap_or(&ip),
        rate_limit::DIAGNOSTIC_REPORT_PER_USER,
    )
    .await?;

    let mut kind: Option<String> = None;
    let mut message: Option<String> = None;
    let mut stack_trace: Option<String> = None;
    let mut details: Option<String> = None;
    let mut app_version: Option<String> = None;
    let mut os_version: Option<String> = None;
    let mut device_model: Option<String> = None;
    let mut screenshot: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("Invalid report".into()))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "screenshot" {
            let data = field
                .bytes()
                .await
                .map_err(|_| AppError::BadRequest("Screenshot too large".into()))?;
            if data.len() > MAX_SCREENSHOT {
                return Err(AppError::BadRequest("Screenshot too large".into()));
            }
            if !data.is_empty() {
                screenshot = Some(data.to_vec());
            }
            continue;
        }
        let text = field.text().await.unwrap_or_default();
        match name.as_str() {
            "kind" => kind = Some(text),
            "message" => message = Some(text),
            "stackTrace" => stack_trace = Some(text),
            "details" => details = Some(text),
            "appVersion" => app_version = Some(text),
            "osVersion" => os_version = Some(text),
            "deviceModel" => device_model = Some(text),
            _ => {}
        }
    }

    let kind = kind.unwrap_or_default();
    let kind = if KINDS.contains(&kind.as_str()) {
        kind
    } else {
        return Err(AppError::BadRequest("Unknown report kind".into()));
    };

    let message = optional(message, MAX_MESSAGE_CHARS)
        .ok_or_else(|| AppError::BadRequest("Report message is required".into()))?;
    let stack_trace = optional(stack_trace, MAX_STACK_CHARS);
    let details = optional(details, MAX_DETAILS_CHARS);
    let app_version = optional(app_version, MAX_META_CHARS).unwrap_or_else(|| "unknown".into());
    let os_version = optional(os_version, MAX_META_CHARS).unwrap_or_else(|| "unknown".into());
    let device_model = optional(device_model, MAX_META_CHARS).unwrap_or_else(|| "unknown".into());

    let screenshot_url = match screenshot {
        Some(bytes) => {
            let (out, ext) =
                tokio::task::spawn_blocking(move || process_image(&bytes, "diagnostic"))
                    .await
                    .map_err(|_| AppError::Internal("Screenshot processing failed".into()))??;
            Some(store_image(&state, out, ext).await?)
        }
        None => None,
    };

    let id = cuid();
    sqlx::query(
        r#"INSERT INTO "DiagnosticReport"
           (id, "userId", kind, message, "stackTrace", details,
            "appVersion", "osVersion", "deviceModel", "screenshotUrl")
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"#,
    )
    .bind(&id)
    .bind(user_id.as_deref())
    .bind(&kind)
    .bind(&message)
    .bind(stack_trace.as_deref())
    .bind(details.as_deref())
    .bind(&app_version)
    .bind(&os_version)
    .bind(&device_model)
    .bind(screenshot_url.as_deref())
    .execute(&state.pool)
    .await?;

    if kind == "manual" {
        email::notify_report(&state.config, "DiagnosticReport", &id);
    }

    Ok(Json(json!({ "id": id, "status": "received" })))
}