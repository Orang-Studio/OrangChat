use std::collections::{HashMap, HashSet};

use sqlx::FromRow;

use crate::error::AppResult;
use crate::models::{ChannelOverwriteRow, ChannelRow};
use crate::permissions::{
    self, ALL_PERMISSIONS, DEFAULT_EVERYONE_PERMISSIONS, MENTION_EVERYONE, VIEW_CHANNEL,
};
use crate::services::membership;
use crate::state::AppState;

pub struct ParsedMentions {
    pub user_ids: Vec<String>,
    pub usernames: Vec<String>,
    pub everyone: bool,
}

pub fn parse_mentions(content: &str) -> ParsedMentions {
    let bytes = content.as_bytes();
    let mut user_ids: Vec<String> = Vec::new();
    let mut usernames: Vec<String> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' && i + 1 < bytes.len() && bytes[i + 1] == b'@' {
            let start = i + 2;
            let mut j = start;
            while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'>' && j > start {
                user_ids.push(content[start..j].to_string());
                i = j + 1;
                continue;
            }
        }
        if bytes[i] == b'@' && !(i > 0 && bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'.')
            {
                j += 1;
            }
            while j > start && bytes[j - 1] == b'.' {
                j -= 1;
            }
            if j > start {
                usernames.push(content[start..j].to_lowercase());
                i = j;
                continue;
            }
        }
        i += 1;
    }
    user_ids.sort();
    user_ids.dedup();
    usernames.sort();
    usernames.dedup();

    let everyone = content.contains("@everyone") || content.contains("@here");
    ParsedMentions {
        user_ids,
        usernames,
        everyone,
    }
}

pub async fn channel_member_ids(state: &AppState, channel: &ChannelRow) -> AppResult<Vec<String>> {
    let rows: Vec<(String,)> = if let Some(server_id) = &channel.server_id {
        sqlx::query_as(r#"SELECT "userId" FROM "ServerMember" WHERE "serverId" = $1"#)
            .bind(server_id)
            .fetch_all(&state.pool)
            .await?
    } else {
        sqlx::query_as(r#"SELECT "userId" FROM "ChannelParticipant" WHERE "channelId" = $1"#)
            .bind(&channel.id)
            .fetch_all(&state.pool)
            .await?
    };
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

async fn channel_member_handles(
    state: &AppState,
    channel: &ChannelRow,
) -> AppResult<Vec<(String, String)>> {
    let rows: Vec<(String, String)> = if let Some(server_id) = &channel.server_id {
        sqlx::query_as(
            r#"SELECT u.id, lower(u.username) FROM "ServerMember" m
               JOIN "User" u ON u.id = m."userId"
               WHERE m."serverId" = $1"#,
        )
        .bind(server_id)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query_as(
            r#"SELECT u.id, lower(u.username) FROM "ChannelParticipant" p
               JOIN "User" u ON u.id = p."userId"
               WHERE p."channelId" = $1"#,
        )
        .bind(&channel.id)
        .fetch_all(&state.pool)
        .await?
    };
    Ok(rows)
}

struct ServerChannelMentionMember {
    user_id: String,
    username: String,
    role_ids: Vec<String>,
}

fn effective_channel_permissions_for_member(
    owner_id: &str,
    everyone_role_id: Option<&String>,
    everyone_perms: i64,
    role_perms: &HashMap<String, i64>,
    overwrites: &[ChannelOverwriteRow],
    user_id: &str,
    member_role_ids: &[String],
) -> i64 {
    if owner_id == user_id {
        return ALL_PERMISSIONS;
    }
    let mut bitfields = Vec::with_capacity(1 + member_role_ids.len());
    bitfields.push(everyone_perms);
    for rid in member_role_ids {
        if let Some(&perms) = role_perms.get(rid) {
            bitfields.push(perms);
        }
    }
    let base = permissions::combine(&bitfields);
    if permissions::has_permission(base, ALL_PERMISSIONS) {
        return base;
    }
    let role_id_set: HashSet<&String> = member_role_ids.iter().collect();
    membership::apply_overwrites(
        base,
        overwrites.iter(),
        &role_id_set,
        everyone_role_id,
        user_id,
    )
}

fn resolve_server_mention_recipients(
    owner_id: &str,
    everyone_role_id: Option<&String>,
    everyone_perms: i64,
    role_perms: &HashMap<String, i64>,
    overwrites: &[ChannelOverwriteRow],
    members: &[ServerChannelMentionMember],
    author_id: &str,
    parsed: &ParsedMentions,
) -> Vec<String> {
    let author_can_mention_everyone = if author_id == owner_id {
        true
    } else if let Some(author) = members.iter().find(|m| m.user_id == author_id) {
        let perms = effective_channel_permissions_for_member(
            owner_id,
            everyone_role_id,
            everyone_perms,
            role_perms,
            overwrites,
            &author.user_id,
            &author.role_ids,
        );
        permissions::has_permission(perms, MENTION_EVERYONE)
    } else {
        false
    };

    let broadcast = parsed.everyone && author_can_mention_everyone;
    if !broadcast && parsed.user_ids.is_empty() && parsed.usernames.is_empty() {
        return Vec::new();
    }

    members
        .iter()
        .filter(|m| m.user_id != author_id)
        .filter(|m| {
            if broadcast {
                return true;
            }
            parsed.user_ids.contains(&m.user_id)
                || (m.username != "everyone"
                    && m.username != "here"
                    && parsed.usernames.contains(&m.username))
        })
        .filter(|m| {
            let perms = effective_channel_permissions_for_member(
                owner_id,
                everyone_role_id,
                everyone_perms,
                role_perms,
                overwrites,
                &m.user_id,
                &m.role_ids,
            );
            permissions::has_permission(perms, VIEW_CHANNEL)
        })
        .map(|m| m.user_id.clone())
        .collect()
}

pub async fn resolve_mention_recipients(
    state: &AppState,
    channel: &ChannelRow,
    author_id: &str,
    parsed: &ParsedMentions,
) -> AppResult<Vec<String>> {
    let Some(server_id) = &channel.server_id else {
        let members = channel_member_handles(state, channel).await?;
        let recipients: Vec<String> = if parsed.everyone {
            members
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| id != author_id)
                .collect()
        } else {
            members
                .into_iter()
                .filter(|(id, username)| {
                    id != author_id
                        && (parsed.user_ids.contains(id) || parsed.usernames.contains(username))
                })
                .map(|(id, _)| id)
                .collect()
        };
        return Ok(recipients);
    };

    if !parsed.everyone && parsed.user_ids.is_empty() && parsed.usernames.is_empty() {
        return Ok(Vec::new());
    }

    let owner_id: Option<String> =
        sqlx::query_scalar(r#"SELECT "ownerId" FROM "Server" WHERE id = $1"#)
            .bind(server_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some(owner_id) = owner_id else {
        return Ok(Vec::new());
    };

    let roles: Vec<(String, i32, i64)> = sqlx::query_as(
        r#"SELECT id, position, permissions FROM "Role" WHERE "serverId" = $1"#,
    )
    .bind(server_id)
    .fetch_all(&state.pool)
    .await?;

    let mut everyone_role_id: Option<String> = None;
    let mut everyone_perms = DEFAULT_EVERYONE_PERMISSIONS;
    let mut role_perms: HashMap<String, i64> = HashMap::with_capacity(roles.len());
    for (id, position, perms) in roles {
        if position == 0 && everyone_role_id.is_none() {
            everyone_role_id = Some(id.clone());
            everyone_perms = perms;
        }
        role_perms.insert(id, perms);
    }

    let overwrites: Vec<ChannelOverwriteRow> =
        sqlx::query_as(r#"SELECT * FROM "ChannelOverwrite" WHERE "channelId" = $1"#)
            .bind(&channel.id)
            .fetch_all(&state.pool)
            .await?;

    let member_rows: Vec<(String, String, String)> = sqlx::query_as(
        r#"SELECT m.id, u.id, lower(u.username) FROM "ServerMember" m
           JOIN "User" u ON u.id = m."userId"
           WHERE m."serverId" = $1"#,
    )
    .bind(server_id)
    .fetch_all(&state.pool)
    .await?;

    let member_role_rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT mr."memberId", mr."roleId" FROM "MemberRole" mr
           JOIN "ServerMember" sm ON sm.id = mr."memberId"
           WHERE sm."serverId" = $1"#,
    )
    .bind(server_id)
    .fetch_all(&state.pool)
    .await?;

    let mut roles_by_member: HashMap<String, Vec<String>> = HashMap::new();
    for (member_id, role_id) in member_role_rows {
        roles_by_member.entry(member_id).or_default().push(role_id);
    }

    let members: Vec<ServerChannelMentionMember> = member_rows
        .into_iter()
        .map(|(member_id, user_id, username)| ServerChannelMentionMember {
            role_ids: roles_by_member.remove(&member_id).unwrap_or_default(),
            user_id,
            username,
        })
        .collect();

    Ok(resolve_server_mention_recipients(
        &owner_id,
        everyone_role_id.as_ref(),
        everyone_perms,
        &role_perms,
        &overwrites,
        &members,
        author_id,
        parsed,
    ))
}

pub async fn add_mentions(
    state: &AppState,
    channel_id: &str,
    recipient_ids: &[String],
) -> AppResult<()> {
    for uid in recipient_ids {
        sqlx::query(
            r#"INSERT INTO "ReadState" ("userId", "channelId", "mentionCount", "updatedAt")
               VALUES ($1, $2, 1, now())
               ON CONFLICT ("userId", "channelId")
               DO UPDATE SET "mentionCount" = "ReadState"."mentionCount" + 1,
                             "updatedAt" = now()"#,
        )
        .bind(uid)
        .bind(channel_id)
        .execute(&state.pool)
        .await?;
    }
    Ok(())
}

pub async fn mark_read(state: &AppState, user_id: &str, channel_id: &str) -> AppResult<()> {
    let latest: Option<String> = sqlx::query_scalar(
        r#"SELECT id FROM "Message" WHERE "channelId" = $1
           ORDER BY "createdAt" DESC, id DESC LIMIT 1"#,
    )
    .bind(channel_id)
    .fetch_optional(&state.pool)
    .await?;

    sqlx::query(
        r#"INSERT INTO "ReadState" ("userId", "channelId", "lastReadMessageId", "mentionCount", "updatedAt")
           VALUES ($1, $2, $3, 0, now())
           ON CONFLICT ("userId", "channelId")
           DO UPDATE SET "lastReadMessageId" = EXCLUDED."lastReadMessageId",
                         "mentionCount" = 0,
                         "updatedAt" = now()"#,
    )
    .bind(user_id)
    .bind(channel_id)
    .bind(latest)
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub async fn is_message_unread(
    state: &AppState,
    user_id: &str,
    message_id: &str,
) -> AppResult<bool> {
    let unread: Option<bool> = sqlx::query_scalar(
        r#"
        SELECT (
            rs."lastReadMessageId" IS NULL
            OR m."createdAt" > COALESCE(
                 (SELECT "createdAt" FROM "Message" WHERE id = rs."lastReadMessageId"),
                 to_timestamp(0)
               )
        )
        FROM "Message" m
        LEFT JOIN "ReadState" rs ON rs."channelId" = m."channelId" AND rs."userId" = $1
        WHERE m.id = $2
        "#,
    )
    .bind(user_id)
    .bind(message_id)
    .fetch_optional(&state.pool)
    .await?
    .flatten();
    Ok(unread.unwrap_or(false))
}

pub async fn mark_unread(
    state: &AppState,
    user_id: &str,
    channel_id: &str,
    message_id: &str,
) -> AppResult<()> {
    let previous: Option<String> = sqlx::query_scalar(
        r#"SELECT m.id FROM "Message" m
           WHERE m."channelId" = $1
             AND (m."createdAt", m.id) <
                 (SELECT t."createdAt", t.id FROM "Message" t WHERE t.id = $2)
           ORDER BY m."createdAt" DESC, m.id DESC LIMIT 1"#,
    )
    .bind(channel_id)
    .bind(message_id)
    .fetch_optional(&state.pool)
    .await?;

    sqlx::query(
        r#"INSERT INTO "ReadState" ("userId", "channelId", "lastReadMessageId", "updatedAt")
           VALUES ($1, $2, $3, now())
           ON CONFLICT ("userId", "channelId")
           DO UPDATE SET "lastReadMessageId" = EXCLUDED."lastReadMessageId",
                         "updatedAt" = now()"#,
    )
    .bind(user_id)
    .bind(channel_id)
    .bind(previous)
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub const UNREAD_COUNT_CAP: i64 = 100;

#[derive(FromRow)]
struct UnreadRow {
    channel_id: String,
    server_id: Option<String>,
    mention_count: i32,
    unread_count: i64,
}

pub struct Unread {
    pub channel_id: String,
    pub server_id: Option<String>,
    pub unread: bool,
    pub unread_count: i64,
    pub mention_count: i32,
}

pub async fn get_unreads(state: &AppState, user_id: &str) -> AppResult<Vec<Unread>> {
    let rows: Vec<UnreadRow> = sqlx::query_as(
        r#"
        WITH accessible AS (
            SELECT c.id
            FROM "Channel" c
            WHERE c.type = 'text'
              AND c."serverId" IN (SELECT "serverId" FROM "ServerMember" WHERE "userId" = $1)
            UNION
            SELECT "channelId" FROM "ChannelParticipant" WHERE "userId" = $1
        )
        SELECT a.id AS channel_id,
               c."serverId" AS server_id,
               COALESCE(rs."mentionCount", 0) AS mention_count,
               (
                   SELECT COUNT(*) FROM (
                       SELECT 1 FROM "Message" m
                       WHERE m."channelId" = a.id
                         AND m."authorId" <> $1
                         AND (
                           rs."lastReadMessageId" IS NULL
                           OR m."createdAt" > COALESCE(
                                (SELECT "createdAt" FROM "Message" WHERE id = rs."lastReadMessageId"),
                                to_timestamp(0)
                              )
                         )
                       LIMIT $2
                   ) capped
               ) AS unread_count
        FROM accessible a
        JOIN "Channel" c ON c.id = a.id
        LEFT JOIN "ReadState" rs ON rs."channelId" = a.id AND rs."userId" = $1
        "#,
    )
    .bind(user_id)
    .bind(UNREAD_COUNT_CAP)
    .fetch_all(&state.pool)
    .await?;

    Ok(rows
        .into_iter()
        .filter(|r| r.unread_count > 0 || r.mention_count > 0)
        .map(|r| Unread {
            channel_id: r.channel_id,
            server_id: r.server_id,
            unread: r.unread_count > 0,
            unread_count: r.unread_count,
            mention_count: r.mention_count,
        })
        .collect())
}

pub async fn get_channel_unread(
    state: &AppState,
    user_id: &str,
    channel_id: &str,
) -> AppResult<Unread> {
    let row: UnreadRow = sqlx::query_as(
        r#"
        SELECT c.id AS channel_id,
               c."serverId" AS server_id,
               COALESCE(rs."mentionCount", 0) AS mention_count,
               (
                   SELECT COUNT(*) FROM (
                       SELECT 1 FROM "Message" m
                       WHERE m."channelId" = c.id
                         AND m."authorId" <> $1
                         AND (
                           rs."lastReadMessageId" IS NULL
                           OR m."createdAt" > COALESCE(
                                (SELECT "createdAt" FROM "Message" WHERE id = rs."lastReadMessageId"),
                                to_timestamp(0)
                              )
                         )
                       LIMIT $3
                   ) capped
               ) AS unread_count
        FROM "Channel" c
        LEFT JOIN "ReadState" rs ON rs."channelId" = c.id AND rs."userId" = $1
        WHERE c.id = $2
        "#,
    )
    .bind(user_id)
    .bind(channel_id)
    .bind(UNREAD_COUNT_CAP)
    .fetch_one(&state.pool)
    .await?;

    Ok(Unread {
        channel_id: row.channel_id,
        server_id: row.server_id,
        unread: row.unread_count > 0,
        unread_count: row.unread_count,
        mention_count: row.mention_count,
    })
}

#[cfg(test)]
mod parse_mention_tests {
    use super::parse_mentions;

    fn names(content: &str) -> Vec<String> {
        parse_mentions(content).usernames
    }

    #[test]
    fn reads_plain_handles() {
        assert_eq!(names("hey @alice and @bob_2"), vec!["alice", "bob_2"]);
    }

    #[test]
    fn handles_are_case_insensitive() {
        assert_eq!(names("@Alice @ALICE"), vec!["alice"]);
    }

    #[test]
    fn a_sentence_final_dot_is_punctuation_not_part_of_the_handle() {
        assert_eq!(names("ask @alice."), vec!["alice"]);
        assert_eq!(names("ask @first.last."), vec!["first.last"]);
    }

    #[test]
    fn punctuation_around_a_handle_does_not_break_it() {
        assert_eq!(names("(@alice) @bob!"), vec!["alice", "bob"]);
    }

    #[test]
    fn an_email_host_is_not_a_mention() {
        assert!(names("mail me at bob@example.com").is_empty());
    }

    #[test]
    fn legacy_id_tokens_still_resolve() {
        let p = parse_mentions("hey <@ckx9f2abc> and @alice");
        assert_eq!(p.user_ids, vec!["ckx9f2abc"]);
        assert_eq!(p.usernames, vec!["alice"]);
    }

    #[test]
    fn an_id_token_is_not_also_read_as_a_handle() {
        assert!(parse_mentions("<@ckx9f2abc>").usernames.is_empty());
    }

    #[test]
    fn broadcasts_are_flagged() {
        assert!(parse_mentions("@everyone ship it").everyone);
        assert!(parse_mentions("@here ship it").everyone);
        assert!(!parse_mentions("@alice ship it").everyone);
    }

    #[test]
    fn non_ascii_text_does_not_panic_or_match() {
        assert_eq!(names("labas @alice, kaip sekasi? ąčęėįšųūž"), vec!["alice"]);
        assert!(names("ačiū").is_empty());
    }
}

#[cfg(test)]
mod mention_permission_tests {
    use std::collections::HashMap;

    use crate::models::ChannelOverwriteRow;
    use crate::permissions::{
        ADMINISTRATOR, DEFAULT_EVERYONE_PERMISSIONS, MENTION_EVERYONE, SEND_MESSAGES, VIEW_CHANNEL,
    };

    use super::{parse_mentions, resolve_server_mention_recipients, ServerChannelMentionMember};

    fn member(user_id: &str, username: &str, roles: &[&str]) -> ServerChannelMentionMember {
        ServerChannelMentionMember {
            user_id: user_id.to_string(),
            username: username.to_string(),
            role_ids: roles.iter().map(|r| (*r).to_string()).collect(),
        }
    }

    fn overwrite(ow_type: &str, target_id: &str, allow: i64, deny: i64) -> ChannelOverwriteRow {
        ChannelOverwriteRow {
            id: format!("ow-{ow_type}-{target_id}"),
            channel_id: "ch1".to_string(),
            ow_type: ow_type.to_string(),
            target_id: target_id.to_string(),
            allow,
            deny,
        }
    }

    #[test]
    fn unprivileged_member_cannot_broadcast_everyone_or_here() {
        let members = vec![
            member("owner", "owner", &[]),
            member("alice", "alice", &[]),
            member("bob", "bob", &[]),
        ];
        let everyone_id = "role-everyone".to_string();
        let roles = HashMap::from([(everyone_id.clone(), DEFAULT_EVERYONE_PERMISSIONS)]);

        let everyone_msg = parse_mentions("@everyone wake up");
        assert!(resolve_server_mention_recipients(
            "owner",
            Some(&everyone_id),
            DEFAULT_EVERYONE_PERMISSIONS,
            &roles,
            &[],
            &members,
            "alice",
            &everyone_msg,
        )
        .is_empty());

        let here_msg = parse_mentions("@here wake up");
        assert!(resolve_server_mention_recipients(
            "owner",
            Some(&everyone_id),
            DEFAULT_EVERYONE_PERMISSIONS,
            &roles,
            &[],
            &members,
            "alice",
            &here_msg,
        )
        .is_empty());

        let mixed = parse_mentions("@everyone hey @bob");
        assert_eq!(
            resolve_server_mention_recipients(
                "owner",
                Some(&everyone_id),
                DEFAULT_EVERYONE_PERMISSIONS,
                &roles,
                &[],
                &members,
                "alice",
                &mixed,
            ),
            vec!["bob"]
        );
    }

    #[test]
    fn privileged_member_or_owner_can_broadcast_only_to_viewable_members() {
        let members = vec![
            member("owner", "owner", &[]),
            member("mod", "mod", &["role-mod"]),
            member("admin", "admin", &["role-admin"]),
            member("vip", "vip", &["role-vip"]),
            member("hidden", "hidden", &[]),
        ];
        let everyone_id = "role-everyone".to_string();
        let roles = HashMap::from([
            (everyone_id.clone(), DEFAULT_EVERYONE_PERMISSIONS),
            ("role-mod".to_string(), MENTION_EVERYONE | VIEW_CHANNEL),
            ("role-admin".to_string(), ADMINISTRATOR),
            ("role-vip".to_string(), VIEW_CHANNEL),
        ]);
        let overwrites = vec![
            overwrite("role", &everyone_id, 0, VIEW_CHANNEL),
            overwrite("role", "role-vip", VIEW_CHANNEL, 0),
            overwrite("role", "role-mod", VIEW_CHANNEL, 0),
        ];

        let parsed = parse_mentions("@everyone announcement");
        let recipients = resolve_server_mention_recipients(
            "owner",
            Some(&everyone_id),
            DEFAULT_EVERYONE_PERMISSIONS,
            &roles,
            &overwrites,
            &members,
            "mod",
            &parsed,
        );
        assert_eq!(recipients, vec!["owner", "admin", "vip"]);

        let owner_recipients = resolve_server_mention_recipients(
            "owner",
            Some(&everyone_id),
            DEFAULT_EVERYONE_PERMISSIONS,
            &roles,
            &overwrites,
            &members,
            "owner",
            &parsed,
        );
        assert_eq!(owner_recipients, vec!["mod", "admin", "vip"]);
    }

    #[test]
    fn channel_overwrite_can_deny_mention_everyone_or_hide_direct_mentions() {
        let members = vec![
            member("owner", "owner", &[]),
            member("mod", "mod", &["role-mod"]),
            member("visible", "visible", &[]),
            member("hidden", "hidden", &[]),
        ];
        let everyone_id = "role-everyone".to_string();
        let roles = HashMap::from([
            (everyone_id.clone(), DEFAULT_EVERYONE_PERMISSIONS),
            ("role-mod".to_string(), MENTION_EVERYONE | SEND_MESSAGES),
        ]);
        let overwrites = vec![
            overwrite("role", "role-mod", 0, MENTION_EVERYONE),
            overwrite("member", "hidden", 0, VIEW_CHANNEL),
        ];

        let broadcast = parse_mentions("@everyone test");
        assert!(resolve_server_mention_recipients(
            "owner",
            Some(&everyone_id),
            DEFAULT_EVERYONE_PERMISSIONS,
            &roles,
            &overwrites,
            &members,
            "mod",
            &broadcast,
        )
        .is_empty());

        let direct = parse_mentions("hi @visible @hidden <@hidden>");
        assert_eq!(
            resolve_server_mention_recipients(
                "owner",
                Some(&everyone_id),
                DEFAULT_EVERYONE_PERMISSIONS,
                &roles,
                &overwrites,
                &members,
                "owner",
                &direct,
            ),
            vec!["visible"]
        );
    }
}