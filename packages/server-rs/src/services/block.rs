use crate::error::{AppError, AppResult};
use crate::ids::cuid;
use crate::models::UserRow;
use crate::state::AppState;

pub async fn blocked_between(state: &AppState, a: &str, b: &str) -> AppResult<bool> {
    let found: Option<String> = sqlx::query_scalar(
        r#"SELECT id FROM "UserBlock"
           WHERE ("blockerId" = $1 AND "blockedId" = $2)
              OR ("blockerId" = $2 AND "blockedId" = $1)
           LIMIT 1"#,
    )
    .bind(a)
    .bind(b)
    .fetch_optional(&state.pool)
    .await?;
    Ok(found.is_some())
}

pub async fn has_blocked(state: &AppState, blocker: &str, blocked: &str) -> AppResult<bool> {
    let found: Option<String> = sqlx::query_scalar(
        r#"SELECT id FROM "UserBlock" WHERE "blockerId" = $1 AND "blockedId" = $2 LIMIT 1"#,
    )
    .bind(blocker)
    .bind(blocked)
    .fetch_optional(&state.pool)
    .await?;
    Ok(found.is_some())
}

pub async fn block(state: &AppState, blocker: &str, blocked: &str) -> AppResult<UserRow> {
    if blocker == blocked {
        return Err(AppError::BadRequest("You cannot block yourself".into()));
    }
    let target: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(blocked)
        .fetch_optional(&state.pool)
        .await?;
    let target = target.ok_or_else(|| AppError::NotFound("User not found".into()))?;

    let mut tx = state.pool.begin().await?;
    sqlx::query(
        r#"INSERT INTO "UserBlock" (id, "blockerId", "blockedId")
           VALUES ($1, $2, $3)
           ON CONFLICT ("blockerId", "blockedId") DO NOTHING"#,
    )
    .bind(cuid())
    .bind(blocker)
    .bind(blocked)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        r#"DELETE FROM "Friendship"
           WHERE ("requesterId" = $1 AND "addresseeId" = $2)
              OR ("requesterId" = $2 AND "addresseeId" = $1)"#,
    )
    .bind(blocker)
    .bind(blocked)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(target)
}

pub async fn unblock(state: &AppState, blocker: &str, blocked: &str) -> AppResult<()> {
    let deleted: Option<String> = sqlx::query_scalar(
        r#"DELETE FROM "UserBlock"
           WHERE "blockerId" = $1 AND "blockedId" = $2
           RETURNING id"#,
    )
    .bind(blocker)
    .bind(blocked)
    .fetch_optional(&state.pool)
    .await?;
    deleted.ok_or_else(|| AppError::NotFound("Not blocked".into()))?;
    Ok(())
}

pub async fn list_blocked(state: &AppState, user_id: &str) -> AppResult<Vec<UserRow>> {
    let rows: Vec<UserRow> = sqlx::query_as(
        r#"SELECT u.* FROM "UserBlock" b
           JOIN "User" u ON u.id = b."blockedId"
           WHERE b."blockerId" = $1
           ORDER BY u."displayName" ASC"#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}