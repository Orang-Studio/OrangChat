use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use crate::error::{AppError, AppResult};
use crate::http::{bad_request, AuthUser};
use crate::services::e2ee;
use crate::state::AppState;
const MAX_VAULT_LEN: usize = 512 * 1024;
const MAX_FIELD_LEN: usize = 512;
const MAX_VAULT_FILES: i64 = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/e2ee/storage-key", get(get_storage_key).post(add_envelopes))
        .route("/me/vault/{name}", get(get_vault).put(put_vault))
        .route("/me/vault-files/{id}", post(keep_file).delete(release_file))
}

async fn active_key(tx: &mut Transaction<'_, Postgres>, user_id: &str) -> AppResult<Option<String>> {
    let key: Option<String> = sqlx::query_scalar(
        r#"SELECT e."keyId" FROM "StorageKeyEnvelope" e
           JOIN "Device" d ON d.id = e."deviceId"
           WHERE e."userId" = $1 AND d."revokedAt" IS NULL
           LIMIT 1"#,
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(key)
}

async fn lock_user(tx: &mut Transaction<'_, Postgres>, user_id: &str) -> AppResult<()> {
    sqlx::query(r#"SELECT id FROM "User" WHERE id = $1 FOR UPDATE"#)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceQuery {
    device_id: String,
}

#[derive(sqlx::FromRow)]
struct EnvelopeRow {
    #[sqlx(rename = "deviceId")]
    device_id: String,
    #[sqlx(rename = "keyId")]
    key_id: String,
    #[sqlx(rename = "createdBy")]
    created_by: String,
    #[sqlx(rename = "ephemeralPub")]
    ephemeral_pub: String,
    #[sqlx(rename = "wrapNonce")]
    wrap_nonce: String,
    wrapped: String,
    signature: String,
}

async fn get_storage_key(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<DeviceQuery>,
) -> AppResult<Json<Value>> {
    e2ee::owned_active_device(&state, &user.user_id, &q.device_id).await?;
    let rows: Vec<EnvelopeRow> = sqlx::query_as(
        r#"SELECT e."deviceId", e."keyId", e."createdBy", e."ephemeralPub", e."wrapNonce", e.wrapped, e.signature
           FROM "StorageKeyEnvelope" e JOIN "Device" d ON d.id = e."deviceId"
           WHERE e."userId" = $1 AND d."revokedAt" IS NULL"#,
    )
    .bind(&user.user_id)
    .fetch_all(&state.pool)
    .await?;
    let envelope = rows.iter().find(|r| r.device_id == q.device_id).map(|r| {
        json!({
            "createdBy": r.created_by,
            "ephemeralPub": r.ephemeral_pub,
            "wrapNonce": r.wrap_nonce,
            "wrapped": r.wrapped,
            "signature": r.signature,
        })
    });
    Ok(Json(json!({
        "keyId": rows.first().map(|r| r.key_id.clone()),
        "envelope": envelope,
        "deviceIds": rows.iter().map(|r| r.device_id.clone()).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopeInput {
    device_id: String,
    created_by: String,
    ephemeral_pub: String,
    wrap_nonce: String,
    wrapped: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopesBody {
    key_id: String,
    envelopes: Vec<EnvelopeInput>,
}

async fn add_envelopes(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<EnvelopesBody>,
) -> AppResult<Json<Value>> {
    if body.key_id.is_empty() || body.key_id.len() > 64 || body.envelopes.len() > 50 {
        return Err(bad_request("Invalid storage key"));
    }
    for env in &body.envelopes {
        let fields = [&env.ephemeral_pub, &env.wrap_nonce, &env.wrapped, &env.signature];
        if fields.iter().any(|f| f.is_empty() || f.len() > MAX_FIELD_LEN) {
            return Err(bad_request("Invalid storage key envelope"));
        }
        e2ee::owned_active_device(&state, &user.user_id, &env.device_id).await?;
        e2ee::owned_active_device(&state, &user.user_id, &env.created_by).await?;
    }

    let mut tx = state.pool.begin().await?;
    lock_user(&mut tx, &user.user_id).await?;
    match active_key(&mut tx, &user.user_id).await? {
        Some(key) if key != body.key_id => {
            return Err(AppError::Conflict("Another storage key is already in use".into()));
        }
        Some(_) => {}
        None => {
            for stmt in [
                r#"DELETE FROM "StorageKeyEnvelope" WHERE "userId" = $1"#,
                r#"DELETE FROM "UserVault" WHERE "userId" = $1"#,
                RELEASE_ALL,
            ] {
                sqlx::query(stmt).bind(&user.user_id).execute(&mut *tx).await?;
            }
        }
    }
    for env in &body.envelopes {
        sqlx::query(
            r#"INSERT INTO "StorageKeyEnvelope"
               ("deviceId", "userId", "keyId", "createdBy", "ephemeralPub", "wrapNonce", wrapped, signature)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
               ON CONFLICT ("deviceId") DO NOTHING"#,
        )
        .bind(&env.device_id)
        .bind(&user.user_id)
        .bind(&body.key_id)
        .bind(&env.created_by)
        .bind(&env.ephemeral_pub)
        .bind(&env.wrap_nonce)
        .bind(&env.wrapped)
        .bind(&env.signature)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

fn check_name(name: &str) -> AppResult<()> {
    if name.is_empty() || name.len() > 32 || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
        return Err(bad_request("Invalid vault name"));
    }
    Ok(())
}

async fn get_vault(
    State(state): State<AppState>,
    user: AuthUser,
    Path(name): Path<String>,
) -> AppResult<Json<Value>> {
    check_name(&name)?;
    let row: Option<(String, String, i32)> = sqlx::query_as(
        r#"SELECT "keyId", data, version FROM "UserVault" WHERE "userId" = $1 AND name = $2"#,
    )
    .bind(&user.user_id)
    .bind(&name)
    .fetch_optional(&state.pool)
    .await?;
    Ok(Json(match row {
        Some((key_id, data, version)) => json!({ "keyId": key_id, "data": data, "version": version }),
        None => json!({ "keyId": null, "data": null, "version": 0 }),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultBody {
    key_id: String,
    data: String,
    if_version: i32,
}

async fn put_vault(
    State(state): State<AppState>,
    user: AuthUser,
    Path(name): Path<String>,
    Json(body): Json<VaultBody>,
) -> AppResult<Json<Value>> {
    check_name(&name)?;
    if body.data.len() > MAX_VAULT_LEN {
        return Err(bad_request("Too much data"));
    }
    let mut tx = state.pool.begin().await?;
    lock_user(&mut tx, &user.user_id).await?;
    if active_key(&mut tx, &user.user_id).await?.as_deref() != Some(body.key_id.as_str()) {
        return Err(AppError::Conflict("Storage key changed".into()));
    }
    let version: Option<i32> = if body.if_version == 0 {
        sqlx::query_scalar(
            r#"INSERT INTO "UserVault" ("userId", name, "keyId", data)
               VALUES ($1, $2, $3, $4)
               ON CONFLICT ("userId", name) DO NOTHING
               RETURNING version"#,
        )
        .bind(&user.user_id)
        .bind(&name)
        .bind(&body.key_id)
        .bind(&body.data)
        .fetch_optional(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar(
            r#"UPDATE "UserVault"
               SET data = $4, "keyId" = $3, version = version + 1, "updatedAt" = CURRENT_TIMESTAMP
               WHERE "userId" = $1 AND name = $2 AND version = $5
               RETURNING version"#,
        )
        .bind(&user.user_id)
        .bind(&name)
        .bind(&body.key_id)
        .bind(&body.data)
        .bind(body.if_version)
        .fetch_optional(&mut *tx)
        .await?
    };
    let version = version.ok_or_else(|| AppError::Conflict("Vault changed".into()))?;
    tx.commit().await?;
    Ok(Json(json!({ "version": version })))
}

const RELEASE_ALL: &str =
    r#"UPDATE "PendingAttachment" SET vault = false, "createdAt" = 'epoch' WHERE "uploaderId" = $1 AND vault"#;

async fn keep_file(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    lock_user(&mut tx, &user.user_id).await?;
    let held: i64 = sqlx::query_scalar(
        r#"SELECT count(*) FROM "PendingAttachment" WHERE "uploaderId" = $1 AND vault"#,
    )
    .bind(&user.user_id)
    .fetch_one(&mut *tx)
    .await?;
    if held >= MAX_VAULT_FILES {
        return Err(bad_request("Too many saved files"));
    }
    let kept = sqlx::query(
        r#"UPDATE "PendingAttachment" SET vault = true
           WHERE id = $1 AND "uploaderId" = $2 AND filename = 'sealed' AND "expiresAt" IS NULL"#,
    )
    .bind(&id)
    .bind(&user.user_id)
    .execute(&mut *tx)
    .await?;
    if kept.rows_affected() == 0 {
        return Err(AppError::NotFound("Upload not found".into()));
    }
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

async fn release_file(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    sqlx::query(
        r#"UPDATE "PendingAttachment" SET vault = false, "createdAt" = 'epoch'
           WHERE id = $1 AND "uploaderId" = $2 AND vault"#,
    )
    .bind(&id)
    .bind(&user.user_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(json!({ "ok": true })))
}