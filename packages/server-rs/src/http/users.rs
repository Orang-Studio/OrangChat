use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use crate::dto::{to_server, to_user};
use crate::error::{AppError, AppResult};
use crate::http::AuthUser;
use crate::models::{ServerRow, UserRow};
use crate::services::{block, friends, presence};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users/blocks", get(list_blocks))
        .route("/users/{userId}/profile", get(get_profile))
        .route("/users/{userId}/block", post(block_user).delete(unblock_user))
}

async fn fetch_user(state: &AppState, user_id: &str) -> AppResult<UserRow> {
    let row: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    row.ok_or_else(|| AppError::NotFound("User not found".into()))
}

async fn mutual_friends(state: &AppState, me: &str, other: &str) -> AppResult<Vec<UserRow>> {
    let rows: Vec<UserRow> = sqlx::query_as(
        r#"WITH mine AS (
             SELECT CASE WHEN "requesterId" = $1 THEN "addresseeId" ELSE "requesterId" END AS id
             FROM "Friendship"
             WHERE status = 'accepted' AND $1 IN ("requesterId", "addresseeId")
           ), theirs AS (
             SELECT CASE WHEN "requesterId" = $2 THEN "addresseeId" ELSE "requesterId" END AS id
             FROM "Friendship"
             WHERE status = 'accepted' AND $2 IN ("requesterId", "addresseeId")
           )
           SELECT u.* FROM "User" u
           JOIN mine ON mine.id = u.id
           JOIN theirs ON theirs.id = u.id
           ORDER BY u."displayName" ASC"#,
    )
    .bind(me)
    .bind(other)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

async fn mutual_servers(state: &AppState, me: &str, other: &str) -> AppResult<Vec<ServerRow>> {
    let rows: Vec<ServerRow> = sqlx::query_as(
        r#"SELECT s.* FROM "Server" s
           JOIN "ServerMember" a ON a."serverId" = s.id AND a."userId" = $1
           JOIN "ServerMember" b ON b."serverId" = s.id AND b."userId" = $2
           ORDER BY s.name ASC"#,
    )
    .bind(me)
    .bind(other)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

async fn get_profile(
    State(state): State<AppState>,
    user: AuthUser,
    Path(user_id): Path<String>,
) -> AppResult<Json<Value>> {
    let me = user.user_id;
    let target = fetch_user(&state, &user_id).await?;
    let is_self = target.id == me;

    let blocked_by = if is_self {
        false
    } else {
        block::has_blocked(&state, &target.id, &me).await?
    };
    let blocking = if is_self {
        false
    } else {
        block::has_blocked(&state, &me, &target.id).await?
    };

    let mut dto = to_user(&target);
    if blocked_by {
        dto.bio = None;
        dto.status = "offline".into();
        dto.devices = Vec::new();
        dto.activities = Vec::new();
    } else {
        if let Ok(status) = presence::get_status(&state, &target.id).await {
            dto.status = status;
        }
        dto.devices = presence::get_devices(&state, &target.id)
            .await
            .unwrap_or_default();
        dto.activities = presence::get_activities(&state, &target.id)
            .await
            .unwrap_or_default();
    }

    let (friends_out, servers_out) = if blocked_by || is_self {
        (Vec::new(), Vec::new())
    } else {
        (
            mutual_friends(&state, &me, &target.id).await?,
            mutual_servers(&state, &me, &target.id).await?,
        )
    };

    let relation = if is_self {
        "self".to_string()
    } else if blocking {
        "blocked".to_string()
    } else if friends::are_friends(&state, &me, &target.id).await? {
        "friend".to_string()
    } else {
        let pending: Option<String> = sqlx::query_scalar(
            r#"SELECT "requesterId" FROM "Friendship"
               WHERE status = 'pending'
                 AND (("requesterId" = $1 AND "addresseeId" = $2)
                   OR ("requesterId" = $2 AND "addresseeId" = $1))
               LIMIT 1"#,
        )
        .bind(&me)
        .bind(&target.id)
        .fetch_optional(&state.pool)
        .await?;
        match pending {
            Some(req) if req == me => "outgoing".to_string(),
            Some(_) => "incoming".to_string(),
            None => "none".to_string(),
        }
    };

    Ok(Json(json!({
        "user": dto,
        "relation": relation,
        "blocking": blocking,
        "blockedBy": blocked_by,
        "mutualFriends": friends_out.iter().map(to_user).collect::<Vec<_>>(),
        "mutualServers": servers_out.iter().map(to_server).collect::<Vec<_>>(),
    })))
}

async fn list_blocks(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Value>> {
    let rows = block::list_blocked(&state, &user.user_id).await?;
    Ok(Json(
        json!({ "items": rows.iter().map(to_user).collect::<Vec<_>>() }),
    ))
}

async fn block_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(user_id): Path<String>,
) -> AppResult<Json<Value>> {
    let target = block::block(&state, &user.user_id, &user_id).await?;
    let _ = state.io().to(format!("user:{}", user.user_id)).emit(
        "user:blocked",
        &json!({ "userId": user_id, "blocked": true }),
    )
    .await;
    Ok(Json(json!({ "user": to_user(&target) })))
}

async fn unblock_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(user_id): Path<String>,
) -> AppResult<Json<Value>> {
    block::unblock(&state, &user.user_id, &user_id).await?;
    let _ = state.io().to(format!("user:{}", user.user_id)).emit(
        "user:blocked",
        &json!({ "userId": user_id, "blocked": false }),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}