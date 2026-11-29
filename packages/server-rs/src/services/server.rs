use std::collections::HashMap;

use serde_json::{json, Value as Json};
use sqlx::QueryBuilder;

use crate::error::{AppError, AppResult};
use crate::http::media_proxy::is_asset_url;
use crate::ids::{cuid, invite_code};
use crate::models::{
    ChannelOverwriteRow, ChannelRow, InviteRow, RoleRow, ServerMemberRow, ServerRow, UserRow,
};
use crate::permissions::DEFAULT_EVERYONE_PERMISSIONS;
use crate::services::user;
use crate::state::AppState;

pub const RESERVED_VANITY_CODES: [&str; 7] = [
    "create", "new", "join", "admin", "api", "login", "signup",
];

pub const COMMUNITY_TAG_ICONS: [&str; 16] = [
    "leaf", "sword", "heart", "flame", "drop", "skull", "moon", "bolt", "star", "mushroom",
    "crown", "shield", "gem", "cat", "gamepad", "rocket",
];

pub const DEFAULT_COMMUNITY_TAG_ICON: &str = "flame";

pub fn valid_vanity_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if !(2..=32).contains(&bytes.len()) {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    {
        return false;
    }
    !RESERVED_VANITY_CODES.contains(&code)
}

pub fn is_valid_community_tag_icon(icon: &str) -> bool {
    COMMUNITY_TAG_ICONS.contains(&icon)
}

pub fn validate_community_tag(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if !(2..=4).contains(&count) {
        return None;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn is_valid_community_tag_color(color: i64) -> bool {
    (0..=0xFFFFFF).contains(&color)
}

pub fn build_community_tag_json(
    server_id: &str,
    server_name: &str,
    tag: &str,
    icon: Option<&str>,
    color: Option<i32>,
) -> Json {
    let icon_slug = icon
        .filter(|i| is_valid_community_tag_icon(i))
        .unwrap_or(DEFAULT_COMMUNITY_TAG_ICON);
    json!({
        "serverId": server_id,
        "serverName": server_name,
        "tag": tag,
        "icon": icon_slug,
        "color": color,
    })
}

pub async fn ensure_community_and_vanity_schema(state: &AppState) -> AppResult<()> {
    let ddl = [
        r#"ALTER TABLE "Server" ADD COLUMN IF NOT EXISTS "vanityCode" TEXT"#,
        r#"ALTER TABLE "Server" ADD COLUMN IF NOT EXISTS "vanityInviteEnabled" BOOLEAN NOT NULL DEFAULT FALSE"#,
        r#"ALTER TABLE "Server" ADD COLUMN IF NOT EXISTS "communityTag" TEXT"#,
        r#"ALTER TABLE "Server" ADD COLUMN IF NOT EXISTS "communityTagIcon" TEXT"#,
        r#"ALTER TABLE "Server" ADD COLUMN IF NOT EXISTS "communityTagColor" INTEGER"#,
        r#"CREATE UNIQUE INDEX IF NOT EXISTS "Server_vanityCode_lower_idx" ON "Server" (lower("vanityCode")) WHERE "vanityCode" IS NOT NULL"#,
        r#"ALTER TABLE "User" ADD COLUMN IF NOT EXISTS "communityTagServerId" TEXT"#,
        r#"ALTER TABLE "User" ADD COLUMN IF NOT EXISTS "communityTag" JSONB"#,
        r#"ALTER TABLE "Role" ADD COLUMN IF NOT EXISTS "icon" TEXT"#,
    ];

    for stmt in ddl {
        sqlx::query(stmt).execute(&state.pool).await?;
    }

    let oranges: Option<(String, String)> = sqlx::query_as(
        r#"SELECT s.id, s."ownerId"
           FROM "Server" s
           JOIN "User" u ON u.id = s."ownerId"
           WHERE lower(s.name) = 'oranges' AND lower(u.username) = 'adas'
           LIMIT 1"#,
    )
    .fetch_optional(&state.pool)
    .await?;

    if let Some((server_id, owner_id)) = oranges {
        let taken_by_other: Option<String> = sqlx::query_scalar(
            r#"SELECT id FROM "Server" WHERE lower("vanityCode") = 'oranges' AND id <> $1 LIMIT 1"#,
        )
        .bind(&server_id)
        .fetch_optional(&state.pool)
        .await?;

        if taken_by_other.is_none() {
            sqlx::query(
                r#"UPDATE "Server"
                   SET "vanityInviteEnabled" = TRUE,
                       "vanityCode" = COALESCE("vanityCode", 'oranges')
                   WHERE id = $1"#,
            )
            .bind(&server_id)
            .execute(&state.pool)
            .await?;

            sqlx::query(
                r#"INSERT INTO "Invite" (code, "serverId", "inviterId", "expiresAt", "maxUses")
                   VALUES ('oranges', $1, $2, NULL, NULL)
                   ON CONFLICT (code) DO NOTHING"#,
            )
            .bind(&server_id)
            .bind(&owner_id)
            .execute(&state.pool)
            .await?;

            tracing::info!(
                server_id = %server_id,
                vanity_code = "oranges",
                "ensured permanent vanity invite for Oranges server"
            );
        } else {
            sqlx::query(r#"UPDATE "Server" SET "vanityInviteEnabled" = TRUE WHERE id = $1"#)
                .bind(&server_id)
                .execute(&state.pool)
                .await?;
            tracing::warn!(
                server_id = %server_id,
                "enabled vanityInviteEnabled for Oranges server, but vanityCode 'oranges' is already taken by another server"
            );
        }
    }

    Ok(())
}

pub struct MemberDetail {
    pub member: ServerMemberRow,
    pub user: UserRow,
    pub role_ids: Vec<String>,
}

pub struct ServerDetail {
    pub server: ServerRow,
    pub channels: Vec<ChannelRow>,
    pub roles: Vec<RoleRow>,
    pub members: Vec<MemberDetail>,
    pub overwrites: Vec<ChannelOverwriteRow>,
}

#[derive(Default)]
pub struct ServerPatch {
    pub name: Option<String>,
    pub icon_url: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub banner_url: Option<Option<String>>,
    pub system_channel_id: Option<Option<String>>,
    pub afk_channel_id: Option<Option<String>>,
    pub afk_timeout: Option<i32>,
    pub default_message_notifications: Option<String>,
    pub vanity_code: Option<Option<String>>,
    pub community_tag: Option<Option<String>>,
    pub community_tag_icon: Option<Option<String>>,
    pub community_tag_color: Option<Option<i32>>,
}

pub struct NewInvite {
    pub expires_in_seconds: Option<i64>,
    pub max_uses: Option<i32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InviteStatus {
    Ok,
    Expired,
    Exhausted,
    Banned,
    AlreadyMember,
}

impl InviteStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            InviteStatus::Ok => "ok",
            InviteStatus::Expired => "expired",
            InviteStatus::Exhausted => "exhausted",
            InviteStatus::Banned => "banned",
            InviteStatus::AlreadyMember => "alreadyMember",
        }
    }

    fn reject(self) -> Option<AppError> {
        match self {
            InviteStatus::Ok | InviteStatus::AlreadyMember => None,
            InviteStatus::Expired => Some(AppError::Permission("Invite has expired".into())),
            InviteStatus::Exhausted => Some(AppError::Permission(
                "Invite has reached its use limit".into(),
            )),
            InviteStatus::Banned => Some(AppError::Permission(
                "You are banned from this server".into(),
            )),
        }
    }
}

pub struct InvitePreview {
    pub invite: InviteRow,
    pub server: ServerRow,
    pub inviter: Option<UserRow>,
    pub member_count: i64,
    pub status: InviteStatus,
}

pub struct CommunityTagPreview {
    pub server: ServerRow,
    pub tag: String,
    pub member_count: i64,
    pub is_member: bool,
}

async fn ensure_vanity_invite(
    state: &AppState,
    server_id: &str,
    inviter_id: &str,
    vanity_code: &str,
) -> AppResult<InviteRow> {
    if let Some(existing) = sqlx::query_as::<_, InviteRow>(
        r#"SELECT * FROM "Invite" WHERE lower(code) = lower($1) AND "serverId" = $2"#,
    )
    .bind(vanity_code)
    .bind(server_id)
    .fetch_optional(&state.pool)
    .await?
    {
        if existing.expires_at.is_none() && existing.max_uses.is_none() {
            return Ok(existing);
        }
        let updated: InviteRow = sqlx::query_as(
            r#"UPDATE "Invite" SET "expiresAt" = NULL, "maxUses" = NULL WHERE code = $1 RETURNING *"#,
        )
        .bind(&existing.code)
        .fetch_one(&state.pool)
        .await?;
        return Ok(updated);
    }

    sqlx::query(
        r#"INSERT INTO "Invite" (code, "serverId", "inviterId", "expiresAt", "maxUses")
           VALUES ($1, $2, $3, NULL, NULL)
           ON CONFLICT (code) DO NOTHING"#,
    )
    .bind(vanity_code)
    .bind(server_id)
    .bind(inviter_id)
    .execute(&state.pool)
    .await?;

    sqlx::query_as::<_, InviteRow>(
        r#"SELECT * FROM "Invite" WHERE lower(code) = lower($1) AND "serverId" = $2"#,
    )
    .bind(vanity_code)
    .bind(server_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Conflict("Vanity invite code is already in use".into()))
}

async fn get_invite(state: &AppState, code: &str) -> AppResult<InviteRow> {
    if let Some(invite) =
        sqlx::query_as::<_, InviteRow>(r#"SELECT * FROM "Invite" WHERE lower(code) = lower($1)"#)
            .bind(code)
            .fetch_optional(&state.pool)
            .await?
    {
        return Ok(invite);
    }

    let srv: Option<ServerRow> =
        sqlx::query_as(r#"SELECT * FROM "Server" WHERE lower("vanityCode") = lower($1)"#)
            .bind(code)
            .fetch_optional(&state.pool)
            .await?;

    if let Some(srv) = srv {
        if let Some(ref vc) = srv.vanity_code {
            return ensure_vanity_invite(state, &srv.id, &srv.owner_id, vc).await;
        }
    }

    Err(AppError::NotFound("Invalid invite".into()))
}

async fn invite_status(
    state: &AppState,
    invite: &InviteRow,
    viewer_id: Option<&str>,
) -> AppResult<InviteStatus> {
    if let Some(user_id) = viewer_id {
        let banned: Option<String> =
            sqlx::query_scalar(r#"SELECT id FROM "Ban" WHERE "serverId" = $1 AND "userId" = $2"#)
                .bind(&invite.server_id)
                .bind(user_id)
                .fetch_optional(&state.pool)
                .await?;
        if banned.is_some() {
            return Ok(InviteStatus::Banned);
        }

        let member: Option<String> = sqlx::query_scalar(
            r#"SELECT id FROM "ServerMember" WHERE "serverId" = $1 AND "userId" = $2"#,
        )
        .bind(&invite.server_id)
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
        if member.is_some() {
            return Ok(InviteStatus::AlreadyMember);
        }
    }

    if let Some(exp) = invite.expires_at {
        if exp < chrono::Utc::now().naive_utc() {
            return Ok(InviteStatus::Expired);
        }
    }
    if let Some(max) = invite.max_uses {
        if invite.uses >= max {
            return Ok(InviteStatus::Exhausted);
        }
    }
    Ok(InviteStatus::Ok)
}

pub async fn get_invite_preview(
    state: &AppState,
    code: &str,
    viewer_id: Option<&str>,
) -> AppResult<InvitePreview> {
    let invite = get_invite(state, code).await?;
    let server = get_server(state, &invite.server_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Invalid invite".into()))?;
    let status = invite_status(state, &invite, viewer_id).await?;

    let inviter: Option<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = $1"#)
        .bind(&invite.inviter_id)
        .fetch_optional(&state.pool)
        .await?;
    let member_count: i64 =
        sqlx::query_scalar(r#"SELECT count(*) FROM "ServerMember" WHERE "serverId" = $1"#)
            .bind(&invite.server_id)
            .fetch_one(&state.pool)
            .await?;

    Ok(InvitePreview {
        invite,
        server,
        inviter,
        member_count,
        status,
    })
}

pub async fn create_server(
    state: &AppState,
    owner_id: &str,
    name: &str,
    icon_url: Option<&str>,
) -> AppResult<ServerRow> {
    let mut tx = state.pool.begin().await?;

    let server: ServerRow = sqlx::query_as(
        r#"INSERT INTO "Server" (id, name, "iconUrl", "ownerId", "updatedAt")
           VALUES ($1, $2, $3, $4, now()) RETURNING *"#,
    )
    .bind(cuid())
    .bind(name)
    .bind(icon_url)
    .bind(owner_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        r#"INSERT INTO "Role" (id, "serverId", name, position, permissions)
           VALUES ($1, $2, '@everyone', 0, $3)"#,
    )
    .bind(cuid())
    .bind(&server.id)
    .bind(DEFAULT_EVERYONE_PERMISSIONS)
    .execute(&mut *tx)
    .await?;

    sqlx::query(r#"INSERT INTO "ServerMember" (id, "serverId", "userId") VALUES ($1, $2, $3)"#)
        .bind(cuid())
        .bind(&server.id)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        r#"INSERT INTO "Channel" (id, "serverId", name, type, position, "updatedAt")
           VALUES ($1, $2, 'general', 'text', 0, now())"#,
    )
    .bind(cuid())
    .bind(&server.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(server)
}

pub async fn get_user_servers(state: &AppState, user_id: &str) -> AppResult<Vec<ServerRow>> {
    Ok(sqlx::query_as(
        r#"SELECT s.* FROM "Server" s
           JOIN "ServerMember" m ON m."serverId" = s.id
           WHERE m."userId" = $1
           ORDER BY s."createdAt" ASC"#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?)
}

pub async fn get_server(state: &AppState, server_id: &str) -> AppResult<Option<ServerRow>> {
    Ok(sqlx::query_as(r#"SELECT * FROM "Server" WHERE id = $1"#)
        .bind(server_id)
        .fetch_optional(&state.pool)
        .await?)
}

pub async fn get_server_detail(
    state: &AppState,
    server_id: &str,
) -> AppResult<Option<ServerDetail>> {
    let Some(server) = get_server(state, server_id).await? else {
        return Ok(None);
    };

    let channels: Vec<ChannelRow> =
        sqlx::query_as(r#"SELECT * FROM "Channel" WHERE "serverId" = $1 ORDER BY position ASC"#)
            .bind(server_id)
            .fetch_all(&state.pool)
            .await?;
    let roles: Vec<RoleRow> =
        sqlx::query_as(r#"SELECT * FROM "Role" WHERE "serverId" = $1 ORDER BY position ASC"#)
            .bind(server_id)
            .fetch_all(&state.pool)
            .await?;
    let member_rows: Vec<ServerMemberRow> =
        sqlx::query_as(r#"SELECT * FROM "ServerMember" WHERE "serverId" = $1"#)
            .bind(server_id)
            .fetch_all(&state.pool)
            .await?;
    let overwrites: Vec<ChannelOverwriteRow> = sqlx::query_as(
        r#"SELECT o.* FROM "ChannelOverwrite" o
           JOIN "Channel" c ON c.id = o."channelId"
           WHERE c."serverId" = $1"#,
    )
    .bind(server_id)
    .fetch_all(&state.pool)
    .await?;

    let user_ids: Vec<String> = member_rows.iter().map(|m| m.user_id.clone()).collect();
    let users: Vec<UserRow> = sqlx::query_as(r#"SELECT * FROM "User" WHERE id = ANY($1)"#)
        .bind(&user_ids)
        .fetch_all(&state.pool)
        .await?;
    let user_map: HashMap<String, UserRow> = users.into_iter().map(|u| (u.id.clone(), u)).collect();

    let member_ids: Vec<String> = member_rows.iter().map(|m| m.id.clone()).collect();
    let mr_rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT "memberId", "roleId" FROM "MemberRole" WHERE "memberId" = ANY($1)"#,
    )
    .bind(&member_ids)
    .fetch_all(&state.pool)
    .await?;
    let mut roles_by_member: HashMap<String, Vec<String>> = HashMap::new();
    for (mid, rid) in mr_rows {
        roles_by_member.entry(mid).or_default().push(rid);
    }

    let members = member_rows
        .into_iter()
        .filter_map(|m| {
            let user = user_map.get(&m.user_id).cloned()?;
            let role_ids = roles_by_member.get(&m.id).cloned().unwrap_or_default();
            Some(MemberDetail {
                member: m,
                user,
                role_ids,
            })
        })
        .collect();

    Ok(Some(ServerDetail {
        server,
        channels,
        roles,
        members,
        overwrites,
    }))
}

async fn assert_channel_of_type(
    state: &AppState,
    server_id: &str,
    channel_id: &str,
    expected_type: &str,
) -> AppResult<()> {
    let row: Option<(Option<String>, String)> =
        sqlx::query_as(r#"SELECT "serverId", type FROM "Channel" WHERE id = $1"#)
            .bind(channel_id)
            .fetch_optional(&state.pool)
            .await?;
    match row {
        Some((Some(sid), ctype)) if sid == server_id && ctype == expected_type => Ok(()),
        Some((Some(sid), _)) if sid == server_id => Err(AppError::BadRequest(format!(
            "Channel must be a {expected_type} channel"
        ))),
        _ => Err(AppError::BadRequest(
            "Channel not found in this server".into(),
        )),
    }
}

pub async fn update_server(
    state: &AppState,
    server_id: &str,
    patch: ServerPatch,
) -> AppResult<ServerRow> {
    if let Some(Some(ref cid)) = patch.system_channel_id {
        assert_channel_of_type(state, server_id, cid, "text").await?;
    }
    if let Some(Some(ref cid)) = patch.afk_channel_id {
        assert_channel_of_type(state, server_id, cid, "voice").await?;
    }
    if let Some(Some(ref vc)) = patch.vanity_code {
        let taken_server: Option<String> = sqlx::query_scalar(
            r#"SELECT id FROM "Server" WHERE lower("vanityCode") = lower($1) AND id <> $2 LIMIT 1"#,
        )
        .bind(vc)
        .bind(server_id)
        .fetch_optional(&state.pool)
        .await?;
        if taken_server.is_some() {
            return Err(AppError::Conflict("Vanity code is already taken".into()));
        }

        let taken_invite: Option<String> = sqlx::query_scalar(
            r#"SELECT "serverId" FROM "Invite" WHERE lower(code) = lower($1) AND "serverId" <> $2 LIMIT 1"#,
        )
        .bind(vc)
        .bind(server_id)
        .fetch_optional(&state.pool)
        .await?;
        if taken_invite.is_some() {
            return Err(AppError::Conflict(
                "Vanity code is already in use by another server".into(),
            ));
        }
    }

    let mut qb: QueryBuilder<sqlx::Postgres> = QueryBuilder::new(r#"UPDATE "Server" SET "#);
    let mut sep = qb.separated(", ");
    let mut has_fields = false;
    if let Some(name) = patch.name {
        sep.push(r#"name = "#).push_bind_unseparated(name);
        has_fields = true;
    }
    if let Some(icon) = patch
        .icon_url
        .filter(|v| !v.as_deref().is_some_and(is_asset_url))
    {
        sep.push(r#""iconUrl" = "#).push_bind_unseparated(icon);
        has_fields = true;
    }
    if let Some(description) = patch.description {
        sep.push(r#"description = "#)
            .push_bind_unseparated(description);
        has_fields = true;
    }
    if let Some(banner) = patch
        .banner_url
        .filter(|v| !v.as_deref().is_some_and(is_asset_url))
    {
        sep.push(r#""bannerUrl" = "#).push_bind_unseparated(banner);
        has_fields = true;
    }
    if let Some(cid) = patch.system_channel_id {
        sep.push(r#""systemChannelId" = "#)
            .push_bind_unseparated(cid);
        has_fields = true;
    }
    if let Some(cid) = patch.afk_channel_id {
        sep.push(r#""afkChannelId" = "#).push_bind_unseparated(cid);
        has_fields = true;
    }
    if let Some(timeout) = patch.afk_timeout {
        sep.push(r#""afkTimeout" = "#)
            .push_bind_unseparated(timeout);
        has_fields = true;
    }
    if let Some(notif) = patch.default_message_notifications {
        sep.push(r#""defaultMessageNotifications" = "#)
            .push_bind_unseparated(notif);
        has_fields = true;
    }
    if let Some(vc) = patch.vanity_code {
        sep.push(r#""vanityCode" = "#).push_bind_unseparated(vc);
        has_fields = true;
    }
    if let Some(tag) = patch.community_tag {
        sep.push(r#""communityTag" = "#).push_bind_unseparated(tag);
        has_fields = true;
    }
    if let Some(icon) = patch.community_tag_icon {
        sep.push(r#""communityTagIcon" = "#)
            .push_bind_unseparated(icon);
        has_fields = true;
    }
    if let Some(color) = patch.community_tag_color {
        sep.push(r#""communityTagColor" = "#)
            .push_bind_unseparated(color);
        has_fields = true;
    }
    if !has_fields {
        return get_server(state, server_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Server not found".into()));
    }
    sep.push(r#""updatedAt" = now()"#);
    qb.push(r#" WHERE id = "#)
        .push_bind(server_id)
        .push(r#" RETURNING *"#);
    Ok(qb
        .build_query_as::<ServerRow>()
        .fetch_one(&state.pool)
        .await?)
}

pub fn is_vanity_private_tester(username: &str) -> bool {
    let target = username.trim().to_ascii_lowercase();
    if target.is_empty() {
        return false;
    }
    let raw = std::env::var("VANITY_TESTERS").unwrap_or_else(|_| "adas".to_string());
    raw.split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .any(|allowed| !allowed.is_empty() && allowed == target)
}

pub async fn sync_vanity_invite(
    state: &AppState,
    server_id: &str,
    inviter_id: &str,
    old_code: Option<&str>,
    new_code: Option<&str>,
) -> AppResult<()> {
    if old_code == new_code {
        return Ok(());
    }
    if let Some(old_vc) = old_code {
        sqlx::query(r#"DELETE FROM "Invite" WHERE "serverId" = $1 AND lower(code) = lower($2)"#)
            .bind(server_id)
            .bind(old_vc)
            .execute(&state.pool)
            .await?;
    }
    if let Some(new_vc) = new_code {
        ensure_vanity_invite(state, server_id, inviter_id, new_vc).await?;
    }
    Ok(())
}

pub async fn sync_member_community_tags(
    state: &AppState,
    before: &ServerRow,
    after: &ServerRow,
) -> AppResult<()> {
    if before.community_tag != after.community_tag {
        let cleared: Vec<UserRow> = sqlx::query_as(
            r#"UPDATE "User"
               SET "communityTagServerId" = NULL, "communityTag" = NULL, "updatedAt" = now()
               WHERE "communityTagServerId" = $1
               RETURNING *"#,
        )
        .bind(&after.id)
        .fetch_all(&state.pool)
        .await?;
        for u in &cleared {
            user::broadcast_user_updated(state, u).await;
        }
    } else if let Some(ref tag) = after.community_tag {
        if before.community_tag_icon != after.community_tag_icon
            || before.community_tag_color != after.community_tag_color
            || before.name != after.name
        {
            let tag_json = build_community_tag_json(
                &after.id,
                &after.name,
                tag,
                after.community_tag_icon.as_deref(),
                after.community_tag_color,
            );
            let updated: Vec<UserRow> = sqlx::query_as(
                r#"UPDATE "User"
                   SET "communityTag" = $2, "updatedAt" = now()
                   WHERE "communityTagServerId" = $1
                   RETURNING *"#,
            )
            .bind(&after.id)
            .bind(&tag_json)
            .fetch_all(&state.pool)
            .await?;
            for u in &updated {
                user::broadcast_user_updated(state, u).await;
            }
        }
    }

    if let Some(ref tag) = after.community_tag {
        let tag_json = build_community_tag_json(
            &after.id,
            &after.name,
            tag,
            after.community_tag_icon.as_deref(),
            after.community_tag_color,
        );
        let owner_updated: Option<UserRow> = sqlx::query_as(
            r#"UPDATE "User"
               SET "communityTagServerId" = $1, "communityTag" = $2, "updatedAt" = now()
               WHERE id = $3 AND ("communityTagServerId" IS NULL OR "communityTagServerId" = $1)
               RETURNING *"#,
        )
        .bind(&after.id)
        .bind(&tag_json)
        .bind(&after.owner_id)
        .fetch_optional(&state.pool)
        .await?;
        if let Some(ref owner) = owner_updated {
            user::broadcast_user_updated(state, owner).await;
        }
    }
    Ok(())
}

pub async fn leave_server(state: &AppState, server_id: &str, user_id: &str) -> AppResult<()> {
    let owner: Option<String> =
        sqlx::query_scalar(r#"SELECT "ownerId" FROM "Server" WHERE id = $1"#)
            .bind(server_id)
            .fetch_optional(&state.pool)
            .await?;
    let owner_id = owner.ok_or_else(|| AppError::NotFound("Server not found".into()))?;
    if owner_id == user_id {
        return Err(AppError::Permission(
            "The owner cannot leave their own server - delete it instead".into(),
        ));
    }

    let deleted =
        sqlx::query(r#"DELETE FROM "ServerMember" WHERE "serverId" = $1 AND "userId" = $2"#)
            .bind(server_id)
            .bind(user_id)
            .execute(&state.pool)
            .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound(
            "You are not a member of this server".into(),
        ));
    }
    if let Some(updated) = sqlx::query_as::<_, UserRow>(
        r#"UPDATE "User"
           SET "communityTagServerId" = NULL, "communityTag" = NULL, "updatedAt" = now()
           WHERE id = $1 AND "communityTagServerId" = $2
           RETURNING *"#,
    )
    .bind(user_id)
    .bind(server_id)
    .fetch_optional(&state.pool)
    .await?
    {
        user::broadcast_user_updated(state, &updated).await;
    }
    Ok(())
}

pub async fn leave_all_non_owned(state: &AppState, user_id: &str) -> AppResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"DELETE FROM "ServerMember" m
           USING "Server" s
           WHERE m."serverId" = s.id
             AND m."userId" = $1
             AND s."ownerId" <> $1
           RETURNING m."serverId""#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;
    let left_ids: Vec<String> = rows.into_iter().map(|(id,)| id).collect();
    if !left_ids.is_empty() {
        if let Some(updated) = sqlx::query_as::<_, UserRow>(
            r#"UPDATE "User"
               SET "communityTagServerId" = NULL, "communityTag" = NULL, "updatedAt" = now()
               WHERE id = $1 AND "communityTagServerId" = ANY($2)
               RETURNING *"#,
        )
        .bind(user_id)
        .bind(&left_ids)
        .fetch_optional(&state.pool)
        .await?
        {
            user::broadcast_user_updated(state, &updated).await;
        }
    }
    Ok(left_ids)
}

pub async fn delete_server(state: &AppState, server_id: &str, user_id: &str) -> AppResult<()> {
    let owner: Option<String> =
        sqlx::query_scalar(r#"SELECT "ownerId" FROM "Server" WHERE id = $1"#)
            .bind(server_id)
            .fetch_optional(&state.pool)
            .await?;
    let owner_id = owner.ok_or_else(|| AppError::Permission("Server not found".into()))?;
    if owner_id != user_id {
        return Err(AppError::Permission(
            "Only the owner can delete this server".into(),
        ));
    }
    let cleared: Vec<UserRow> = sqlx::query_as(
        r#"UPDATE "User"
           SET "communityTagServerId" = NULL, "communityTag" = NULL, "updatedAt" = now()
           WHERE "communityTagServerId" = $1
           RETURNING *"#,
    )
    .bind(server_id)
    .fetch_all(&state.pool)
    .await?;
    sqlx::query(r#"DELETE FROM "Server" WHERE id = $1"#)
        .bind(server_id)
        .execute(&state.pool)
        .await?;
    for u in &cleared {
        user::broadcast_user_updated(state, u).await;
    }
    Ok(())
}

pub async fn create_invite(
    state: &AppState,
    server_id: &str,
    inviter_id: &str,
    opts: NewInvite,
) -> AppResult<InviteRow> {
    if opts.expires_in_seconds.is_none() && opts.max_uses.is_none() {
        let vanity_code: Option<Option<String>> =
            sqlx::query_scalar(r#"SELECT "vanityCode" FROM "Server" WHERE id = $1"#)
                .bind(server_id)
                .fetch_optional(&state.pool)
                .await?;
        if let Some(Some(vc)) = vanity_code {
            if !vc.is_empty() {
                return ensure_vanity_invite(state, server_id, inviter_id, &vc).await;
            }
        }
    }

    let expires_at = opts
        .expires_in_seconds
        .map(|s| chrono::Utc::now().naive_utc() + chrono::Duration::seconds(s));

    for _ in 0..5 {
        let res = sqlx::query_as::<_, InviteRow>(
            r#"INSERT INTO "Invite" (code, "serverId", "inviterId", "expiresAt", "maxUses")
               VALUES ($1, $2, $3, $4, $5) RETURNING *"#,
        )
        .bind(invite_code())
        .bind(server_id)
        .bind(inviter_id)
        .bind(expires_at)
        .bind(opts.max_uses)
        .fetch_one(&state.pool)
        .await;
        if let Ok(row) = res {
            return Ok(row);
        }
    }
    Err(AppError::Internal(
        "Could not generate a unique invite code".into(),
    ))
}

pub async fn join_via_invite(
    state: &AppState,
    code: &str,
    user_id: &str,
) -> AppResult<Option<ServerRow>> {
    let invite = get_invite(state, code).await?;
    let status = invite_status(state, &invite, Some(user_id)).await?;
    if let Some(err) = status.reject() {
        return Err(err);
    }

    if status != InviteStatus::AlreadyMember {
        let mut tx = state.pool.begin().await?;
        sqlx::query(r#"INSERT INTO "ServerMember" (id, "serverId", "userId") VALUES ($1, $2, $3)"#)
            .bind(cuid())
            .bind(&invite.server_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(r#"UPDATE "Invite" SET uses = uses + 1 WHERE code = $1"#)
            .bind(&invite.code)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }

    get_server(state, &invite.server_id).await
}

pub async fn get_community_tag_preview(
    state: &AppState,
    server_id: &str,
    user_id: &str,
) -> AppResult<CommunityTagPreview> {
    let server = get_server(state, server_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Community tag not found".into()))?;
    let tag = server
        .community_tag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::NotFound("Community tag not found".into()))?
        .to_string();
    let member_count: i64 =
        sqlx::query_scalar(r#"SELECT count(*) FROM "ServerMember" WHERE "serverId" = $1"#)
            .bind(server_id)
            .fetch_one(&state.pool)
            .await?;
    let is_member: bool = sqlx::query_scalar(
        r#"SELECT EXISTS(SELECT 1 FROM "ServerMember" WHERE "serverId" = $1 AND "userId" = $2)"#,
    )
    .bind(server_id)
    .bind(user_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(CommunityTagPreview {
        server,
        tag,
        member_count,
        is_member,
    })
}

pub async fn join_via_community_tag(
    state: &AppState,
    server_id: &str,
    user_id: &str,
) -> AppResult<(ServerRow, bool)> {
    let server = get_server(state, server_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Community tag not found".into()))?;
    let has_tag = server
        .community_tag
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    if !has_tag {
        return Err(AppError::NotFound("Community tag not found".into()));
    }
    let banned: Option<String> =
        sqlx::query_scalar(r#"SELECT id FROM "Ban" WHERE "serverId" = $1 AND "userId" = $2"#)
            .bind(server_id)
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?;
    if banned.is_some() {
        return Err(AppError::Permission(
            "You are banned from this server".into(),
        ));
    }
    let existing: Option<String> = sqlx::query_scalar(
        r#"SELECT id FROM "ServerMember" WHERE "serverId" = $1 AND "userId" = $2"#,
    )
    .bind(server_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;
    if existing.is_some() {
        return Ok((server, true));
    }
    let res = sqlx::query(
        r#"INSERT INTO "ServerMember" (id, "serverId", "userId") VALUES ($1, $2, $3)
           ON CONFLICT ("serverId", "userId") DO NOTHING"#,
    )
    .bind(cuid())
    .bind(server_id)
    .bind(user_id)
    .execute(&state.pool)
    .await?;
    Ok((server, res.rows_affected() == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanity_code_validation_accepts_valid_slugs() {
        assert!(valid_vanity_code("oranges"));
        assert!(valid_vanity_code("ab"));
        assert!(valid_vanity_code("my-cool-server-123"));
        assert!(valid_vanity_code("01234567890123456789012345678901"));
    }

    #[test]
    fn vanity_code_validation_rejects_invalid_and_reserved() {
        assert!(!valid_vanity_code(""));
        assert!(!valid_vanity_code("a"));
        assert!(!valid_vanity_code("012345678901234567890123456789012"));
        assert!(!valid_vanity_code("-leading-hyphen"));
        assert!(!valid_vanity_code("UpperCase"));
        assert!(!valid_vanity_code("has_underscore"));
        assert!(!valid_vanity_code("has space"));
        assert!(!valid_vanity_code("bad/slash"));
        for reserved in RESERVED_VANITY_CODES {
            assert!(!valid_vanity_code(reserved), "should reject reserved {reserved}");
        }
    }

    #[test]
    fn community_tag_validation_enforces_length_and_characters() {
        assert_eq!(validate_community_tag("ORNG"), Some("ORNG".to_string()));
        assert_eq!(validate_community_tag("  hi "), Some("hi".to_string()));
        assert_eq!(validate_community_tag("🔥🍊"), Some("🔥🍊".to_string()));
        assert_eq!(validate_community_tag("a"), None);
        assert_eq!(validate_community_tag(""), None);
        assert_eq!(validate_community_tag("   "), None);
        assert_eq!(validate_community_tag("ABCDE"), None);
        assert_eq!(validate_community_tag("A B"), None);
        assert_eq!(validate_community_tag("A\nB"), None);
        assert_eq!(validate_community_tag("A\0B"), None);
    }

    #[test]
    fn community_tag_icon_and_color_validation() {
        assert_eq!(COMMUNITY_TAG_ICONS.len(), 16);
        for slug in COMMUNITY_TAG_ICONS {
            assert!(is_valid_community_tag_icon(slug));
        }
        assert!(!is_valid_community_tag_icon("unknown"));
        assert!(!is_valid_community_tag_icon(""));

        assert!(is_valid_community_tag_color(0));
        assert!(is_valid_community_tag_color(0xFF7A18));
        assert!(is_valid_community_tag_color(0xFFFFFF));
        assert!(!is_valid_community_tag_color(-1));
        assert!(!is_valid_community_tag_color(0x1000000));
    }

    #[test]
    fn build_community_tag_json_shape_and_default_icon() {
        let tag = build_community_tag_json("srv_1", "Oranges", "ORNG", Some("crown"), Some(0xFF7A18));
        assert_eq!(tag["serverId"], "srv_1");
        assert_eq!(tag["serverName"], "Oranges");
        assert_eq!(tag["tag"], "ORNG");
        assert_eq!(tag["icon"], "crown");
        assert_eq!(tag["color"], 0xFF7A18);

        let fallback = build_community_tag_json("srv_2", "Test", "TS", None, None);
        assert_eq!(fallback["icon"], DEFAULT_COMMUNITY_TAG_ICON);
        assert!(fallback["color"].is_null());

        let invalid_icon = build_community_tag_json("srv_3", "Test", "TS", Some("bogus"), Some(0));
        assert_eq!(invalid_icon["icon"], DEFAULT_COMMUNITY_TAG_ICON);
    }
}