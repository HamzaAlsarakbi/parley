use crate::{
    auth::{AppState, SessionUser},
    db::Db,
    error::{ApiError, ApiResult},
};
use axum::{
    Json,
    extract::{Query, State},
};
use parley_core::{
    MAX_GROUPS_PER_USER, MAX_MEMBERS_PER_GROUP, WatchDispatchEvent, validate_body,
    validate_description, validate_title,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

#[derive(Deserialize, Default)]
pub struct Selection {
    pub group: Option<String>,
    pub before: Option<i64>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Home {
        thread: String,
    },
    Create {
        name: String,
        description: String,
        link: String,
    },
    Add {
        group: String,
        username: String,
    },
    Remove {
        group: String,
        username: String,
    },
    Transfer {
        group: String,
        username: String,
    },
    Leave {
        group: String,
    },
    Mode {
        group: String,
        mode: String,
    },
    Post {
        group: String,
        root: Option<i64>,
        body: String,
    },
}

fn denied() -> ApiError {
    ApiError::Forbidden("Group access denied".into())
}

fn member(c: &Connection, uid: &str, g: &str) -> ApiResult<bool> {
    let sql = "SELECT b.admin = ?1 FROM boards b JOIN memberships m ON m.board = b.id
               WHERE m.user_id = ?1 AND b.id = ?2";
    c.query_row(sql, [uid, g], |r| r.get(0))
        .optional()?
        .ok_or_else(denied)
}

const ELIGIBLE: &str = "SELECT DISTINCT h.username, h.user_id FROM active_homes h
 JOIN share_grants s
   ON s.owner_id = h.user_id AND s.grantee_id = ?1
   AND (
     s.scope = 'all_threads'
     OR (s.scope = 'project' AND s.project_id = h.project_id)
     OR (s.scope = 'thread' AND s.thread_id = h.thread_id)
   )
 WHERE h.user_id <> ?1";

fn validate_group_link(raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ApiError::bad_request(
            "Link must be an HTTP or HTTPS URL up to 2048 characters without whitespace or control characters",
        ));
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| ApiError::bad_request("Enter a valid HTTP or HTTPS link"))?;
    if !matches!(parsed.scheme(), "https" | "http")
        || !parsed.has_host()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.as_str().len() > 2048
    {
        return Err(ApiError::bad_request(
            "Enter an HTTP or HTTPS link without embedded credentials",
        ));
    }
    Ok(parsed.to_string())
}

pub fn read(db: &Db, uid: &str, q: Selection) -> ApiResult<Value> {
    let c = db.lock();
    let mut boards = c.prepare(
        "SELECT b.id, b.name, b.description, b.link, u.username, m.mode
         FROM boards b
         JOIN memberships m ON b.id = m.board
         JOIN users u ON u.id = b.admin
         WHERE m.user_id = ?1
         ORDER BY m.seniority",
    )?;
    let groups = boards
        .query_map([uid], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "description": r.get::<_, String>(2)?,
                "link": r.get::<_, String>(3)?,
                "admin": r.get::<_, String>(4)?,
                "mode": r.get::<_, String>(5)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let home: Option<String> = c
        .query_row(
            "SELECT thread_id FROM active_homes WHERE user_id = ?1",
            [uid],
            |r| r.get(0),
        )
        .optional()?;

    let mut choices_stmt = c.prepare(
        "SELECT t.id, p.slug || '/' || t.slug
         FROM threads t
         JOIN projects p ON p.id = t.project_id
         WHERE p.owner_id = ?1 AND t.deleted_at IS NULL AND p.deleted_at IS NULL
         ORDER BY p.slug, t.slug",
    )?;
    let choices = choices_stmt
        .query_map([uid], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "address": r.get::<_, String>(1)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut result = json!({
        "groups": groups,
        "home": home,
        "choices": choices,
    });

    if let Some(g) = q.group {
        let admin = member(&c, uid, &g)?;
        if admin {
            let eligible = c
                .prepare(ELIGIBLE)?
                .query_map([uid], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            result["eligible"] = json!(eligible);
        }
        let mut roster = c.prepare(
            "SELECT u.username
             FROM memberships m
             JOIN users u ON m.user_id = u.id
             WHERE m.board = ?1
             ORDER BY m.seniority",
        )?;
        let members = roster
            .query_map([&g], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        result["members"] = json!(members);

        let mut history = c.prepare(
            "WITH page AS (
                SELECT id, root FROM board_posts
                WHERE board = ?1 AND id < ?2
                ORDER BY id DESC
                LIMIT 50
             )
             SELECT p.id, u.username, p.root, p.body, p.created, p.id IN (SELECT id FROM page)
             FROM board_posts p
             JOIN users u ON u.id = p.author
             WHERE p.board = ?1
               AND p.id IN (SELECT id FROM page UNION SELECT root FROM page)
             ORDER BY p.id DESC",
        )?;
        let mut posts = history
            .query_map(params![g, q.before.unwrap_or(i64::MAX)], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "author": r.get::<_, String>(1)?,
                    "root": r.get::<_, Option<i64>>(2)?,
                    "body": r.get::<_, String>(3)?,
                    "created": r.get::<_, String>(4)?,
                    "in_page": r.get::<_, bool>(5)?,
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        posts.reverse();
        let mut page = posts.iter().filter(|p| p["in_page"] == true);
        if let Some(first) = page.next()
            && page.count() == 49
        {
            result["before"] = first["id"].clone();
        }
        result["posts"] = json!(posts);
    }
    Ok(result)
}

pub fn search_groups(db: &Db, uid: &str) -> ApiResult<Vec<Value>> {
    let c = db.lock();
    let mut stmt = c.prepare(
        "SELECT b.id, b.name, b.description, m.mode,
                (SELECT COUNT(*) FROM memberships m2 WHERE m2.board = b.id) AS member_count
         FROM boards b
         JOIN memberships m ON m.board = b.id
         WHERE m.user_id = ?1
         ORDER BY m.seniority",
    )?;
    let rows = stmt
        .query_map([uid], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "description": r.get::<_, String>(2)?,
                "mode": r.get::<_, String>(3)?,
                "member_count": r.get::<_, i64>(4)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub async fn list(
    State(s): State<Arc<AppState>>,
    SessionUser(a): SessionUser,
    Query(q): Query<Selection>,
) -> ApiResult<Json<Value>> {
    Ok(Json(read(&s.db, &a.user.id, q)?))
}

struct ApplyOutcome {
    id: String,
    post: Option<i64>,
    recipients: Vec<String>,
    revoked_user_id: Option<String>,
}

fn apply(db: &Db, uid: &str, change: Change) -> ApiResult<ApplyOutcome> {
    let mut c = db.lock();
    let tx = c.transaction()?;
    let mut post = None;
    let mut recipients = vec![uid.to_owned()];
    let mut revoked_user_id = None;

    let id = match change {
        Change::Home { thread } => {
            if thread.trim().is_empty() {
                tx.execute("DELETE FROM homes WHERE user_id = ?1", [uid])?;
            } else {
                let sql = "INSERT INTO homes SELECT ?1, t.id
                           FROM threads t JOIN projects p ON t.project_id = p.id
                           WHERE p.owner_id = ?1 AND t.id = ?2 AND t.deleted_at IS NULL AND p.deleted_at IS NULL
                           ON CONFLICT(user_id) DO UPDATE SET thread_id = excluded.thread_id";
                if tx.execute(sql, [uid, &thread])? == 0 {
                    return Err(denied());
                }
            }
            String::new()
        }
        Change::Create {
            name,
            description,
            link,
        } => {
            let group_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM memberships WHERE user_id = ?1",
                [uid],
                |r| r.get(0),
            )?;
            if group_count >= MAX_GROUPS_PER_USER {
                return Err(ApiError::Conflict(
                    "group_limit",
                    format!("Maximum {MAX_GROUPS_PER_USER} groups per user reached"),
                ));
            }
            let clean_link = validate_group_link(&link)?;
            let clean_name = validate_title(&name)?;
            let clean_desc = validate_description(&description)?;
            let g = format!("grp_{}", uuid::Uuid::new_v4().simple());
            tx.execute(
                "INSERT INTO boards(id, name, description, link, admin) VALUES(?1, ?2, ?3, ?4, ?5)",
                params![g, clean_name, clean_desc, clean_link, uid],
            )?;
            tx.execute(
                "INSERT INTO memberships(board, user_id) VALUES(?1, ?2)",
                [&g, uid],
            )?;
            g
        }
        Change::Add { group, username } => {
            if !member(&tx, uid, &group)? {
                return Err(denied());
            }
            let member_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM memberships WHERE board = ?1",
                [&group],
                |r| r.get(0),
            )?;
            if member_count >= MAX_MEMBERS_PER_GROUP {
                return Err(ApiError::Conflict(
                    "member_limit",
                    format!("Maximum {MAX_MEMBERS_PER_GROUP} members per group reached"),
                ));
            }
            let target_uid: Option<String> = tx
                .query_row(
                    &format!("SELECT user_id FROM ({ELIGIBLE}) WHERE username = ?2"),
                    [uid, &username],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(target_uid) = target_uid else {
                return Err(ApiError::bad_request(
                    "Choose a new member who shared their home thread with you",
                ));
            };
            let target_group_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM memberships WHERE user_id = ?1",
                [&target_uid],
                |r| r.get(0),
            )?;
            if target_group_count >= MAX_GROUPS_PER_USER {
                return Err(ApiError::Conflict(
                    "group_limit",
                    format!("User reached the maximum of {MAX_GROUPS_PER_USER} groups"),
                ));
            }
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO memberships(board, user_id) VALUES(?1, ?2)",
                [&group, &target_uid],
            )?;
            if inserted == 0 {
                return Err(ApiError::bad_request("User is already a group member"));
            }
            group
        }
        Change::Remove { group, username } => {
            if !member(&tx, uid, &group)? {
                return Err(denied());
            }
            let target_uid: Option<String> = tx
                .query_row(
                    "SELECT m.user_id FROM memberships m JOIN users u ON u.id = m.user_id
                     WHERE m.board = ?1 AND u.username = ?2",
                    [&group, &username],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(target_uid) = target_uid else {
                return Err(ApiError::bad_request("User is not a member of this group"));
            };
            if target_uid == uid {
                return Err(ApiError::bad_request(
                    "Use leave to remove yourself from a group",
                ));
            }
            tx.execute(
                "DELETE FROM memberships WHERE board = ?1 AND user_id = ?2",
                [&group, &target_uid],
            )?;
            recipients.push(target_uid.clone());
            revoked_user_id = Some(target_uid);
            group
        }
        Change::Transfer { group, username } => {
            if !member(&tx, uid, &group)? {
                return Err(denied());
            }
            let sql = "UPDATE boards
                       SET admin = (SELECT id FROM users WHERE username = ?1)
                       WHERE id = ?2
                         AND EXISTS(
                           SELECT 1 FROM memberships m JOIN users u ON u.id = m.user_id
                           WHERE m.board = ?2 AND u.username = ?1
                         )";
            if tx.execute(sql, [&username, &group])? == 0 {
                return Err(ApiError::bad_request("Choose an existing group member"));
            }
            group
        }
        Change::Leave { group } => {
            member(&tx, uid, &group)?;
            tx.execute(
                "DELETE FROM memberships WHERE board = ?1 AND user_id = ?2",
                [&group, uid],
            )?;
            revoked_user_id = Some(uid.to_owned());
            group
        }
        Change::Mode { group, mode } => {
            member(&tx, uid, &group)?;
            if !matches!(mode.as_str(), "manual" | "mentions" | "all") {
                return Err(ApiError::bad_request("Unknown notification mode"));
            }
            tx.execute(
                "UPDATE memberships SET mode = ?1 WHERE board = ?2 AND user_id = ?3",
                [&mode, &group, uid],
            )?;
            group
        }
        Change::Post { group, root, body } => {
            member(&tx, uid, &group)?;
            let sql = "SELECT EXISTS(SELECT 1 FROM board_posts WHERE board = ?1 AND id = ?2 AND root IS NULL)";
            if let Some(root_id) = root
                && !tx.query_row(sql, params![group, root_id], |r| r.get::<_, bool>(0))?
            {
                return Err(ApiError::bad_request(
                    "Choose a top-level post in this group",
                ));
            }
            tx.execute(
                "INSERT INTO board_posts(board, author, root, body, created) VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    group,
                    uid,
                    root,
                    validate_body(&body)?,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
            post = Some(tx.last_insert_rowid());
            group
        }
    };

    if !id.is_empty() {
        let mut stmt =
            tx.prepare("SELECT user_id FROM memberships WHERE board = ?1 AND user_id <> ?2")?;
        let others = stmt
            .query_map([&id, uid], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for other in others {
            if !recipients.contains(&other) {
                recipients.push(other);
            }
        }
    }

    tx.commit()?;
    Ok(ApplyOutcome {
        id,
        post,
        recipients,
        revoked_user_id,
    })
}

pub async fn change(
    State(s): State<Arc<AppState>>,
    SessionUser(a): SessionUser,
    Json(action): Json<Change>,
) -> ApiResult<Json<Value>> {
    if !s.limiter.check(
        &format!("groups:{}", a.user.id),
        60,
        Duration::from_secs(60),
    ) {
        return Err(ApiError::RateLimited);
    }
    let outcome = apply(&s.db, &a.user.id, action)?;
    for uid in outcome.recipients {
        s.events.publish_dashboard(&uid, "group.changed", json!({}));
        if let Some(post_id) = outcome.post
            && uid != a.user.id
            && matches!(dispatch(&s.db, &uid, post_id), Ok(Some(_)))
        {
            s.events.publish_group(uid, post_id);
        }
    }
    if let Some(revoked_uid) = outcome.revoked_user_id {
        s.events.publish_group_membership_revoked(&revoked_uid);
    }
    Ok(Json(json!({ "id": outcome.id })))
}

pub(crate) fn mentions(body: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '@');
    body.match_indices('@').any(|(i, _)| {
        !body[..i].ends_with(word)
            && body[i + 1..]
                .get(..name.len())
                .is_some_and(|v| v.eq_ignore_ascii_case(name))
            && !body[i + 1 + name.len()..].starts_with(word)
    })
}

/// Rechecks membership, notification mode, and active non-paused home at delivery time.
pub fn dispatch(db: &Db, uid: &str, id: i64) -> ApiResult<Option<WatchDispatchEvent>> {
    let c = db.lock();
    let sql = "SELECT b.id, b.name, u.username, p.body, h.username, h.project, h.thread, m.mode, p.root
               FROM board_posts p
               JOIN boards b ON p.board = b.id
               JOIN users u ON u.id = p.author
               JOIN memberships m ON m.board = b.id
               JOIN active_homes h ON h.user_id = m.user_id
               WHERE p.id = ?1 AND m.user_id = ?2 AND p.author <> m.user_id AND h.paused = 0 AND m.mode <> 'manual'";
    Ok(c.query_row(sql, params![id, uid], |r| {
        let body: String = r.get(3)?;
        let name: String = r.get(4)?;
        if r.get::<_, String>(7)? == "mentions" && !mentions(&body, &name) {
            return Ok(None);
        }
        let project: String = r.get(5)?;
        let thread: String = r.get(6)?;
        let root = r.get::<_, Option<i64>>(8)?.unwrap_or(id);
        Ok(Some(WatchDispatchEvent {
            event_id: 0,
            parley_id: r.get(0)?,
            msg_seq: id,
            thread_address: format!("{name}/{project}/{thread}"),
            project,
            thread,
            sender: r.get(2)?,
            subject: format!("{} · thread {root}", r.get::<_, String>(1)?),
            body,
            turn_count: 0,
            max_turns: 0,
        }))
    })
    .optional()?
    .flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_match_whole_word_case_insensitive_only() {
        assert!(mentions("@noah!", "noah"));
        assert!(mentions("(@noah)", "noah"));
        assert!(mentions("hi @NOAH, check this", "noah"));
        assert!(!mentions("user@noah", "noah"));
        assert!(!mentions("@noah-2", "noah"));
        assert!(!mentions("@@noah", "noah"));
        assert!(!mentions("@noah_dev", "noah"));
    }

    #[test]
    fn group_link_validation_blocks_unsafe_schemes_and_userinfo() {
        assert_eq!(validate_group_link("").unwrap(), "");
        assert!(validate_group_link("https://github.com/org/repo").is_ok());
        assert!(validate_group_link("http://example.org/docs").is_ok());
        assert!(validate_group_link("javascript:alert(1)").is_err());
        assert!(validate_group_link("data:text/html,hi").is_err());
        assert!(validate_group_link("https://user:pass@example.org").is_err());
        assert!(validate_group_link("https://example.org/a b").is_err());
        assert!(validate_group_link(&format!("https://example.org/{}", "a".repeat(2040))).is_err());
    }
}
