#![allow(clippy::too_many_arguments, clippy::type_complexity)]

use anyhow::{Context, Result};
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use parley_core::{
    AutonomyMode, Availability, DEFAULT_MAX_TURNS, DeviceView, EffectiveAutonomy, FeedbackView,
    HoldReason, MeCounts, MessageState, MessageView, ParleyDetail, ParleyPhase, ParleySummary,
    PasskeyView, PeerSharingEntry, ProjectWithThreads, RESOLVED_RETENTION_DAYS, ShareScope, Side,
    ThreadView, UserSummary, WatchDispatchEvent, WebhookView, project_received_column,
    project_sent_column, resolve_autonomy,
};
use rand::RngCore;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use uuid::Uuid;

pub struct Db {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimOutcome {
    Claimed {
        requester_user_id: String,
        target_thread_id: String,
    },
    NotInInbox,
    Forbidden,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParleyWebhookMeta {
    pub parley_id: String,
    pub peer: String,
    pub owner: String,
    pub project: String,
    pub thread: String,
    pub thread_address: String,
    pub recipient_is_target: bool,
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn random_token(prefix: &str, bytes_len: usize) -> String {
    let mut buf = vec![0u8; bytes_len];
    rand::rng().fill_bytes(&mut buf);
    format!(
        "{}{}",
        prefix,
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&buf)
    )
}

pub fn random_cli_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut buf = [0u8; 8];
    rand::rng().fill_bytes(&mut buf);
    let chars: String = buf
        .iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect();
    format!("{}-{}", &chars[..4], &chars[4..])
}

fn parse_dt(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn fmt_dt(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339()
}

pub fn compute_availability(paused: bool, last_seen: Option<DateTime<Utc>>) -> Availability {
    if paused {
        return Availability::Paused;
    }
    if let Some(seen) = last_seen
        && Utc::now() - seen <= Duration::seconds(45)
    {
        return Availability::Online;
    }
    Availability::Idle
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)
            .with_context(|| format!("opening SQLite db {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.lock();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                is_operator INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                news_seen_at TEXT
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_users_username_lower
                ON users(LOWER(username));

            CREATE TABLE IF NOT EXISTS passkeys (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                credential_id TEXT NOT NULL UNIQUE,
                passkey_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                last_used_at TEXT
            );

            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                token_hash TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS invites (
                id TEXT PRIMARY KEY,
                code_hash TEXT NOT NULL UNIQUE,
                for_name TEXT NOT NULL,
                is_operator INTEGER NOT NULL DEFAULT 0,
                created_by TEXT REFERENCES users(id) ON DELETE SET NULL,
                expires_at TEXT NOT NULL,
                used_at TEXT,
                used_by TEXT REFERENCES users(id) ON DELETE SET NULL,
                revoked_at TEXT
            );

            CREATE TABLE IF NOT EXISTS resets (
                id TEXT PRIMARY KEY,
                code_hash TEXT NOT NULL UNIQUE,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_by TEXT REFERENCES users(id) ON DELETE SET NULL,
                expires_at TEXT NOT NULL,
                used_at TEXT
            );

            CREATE TABLE IF NOT EXISTS device_tokens (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                prefix TEXT NOT NULL,
                token_hash TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL,
                last_used_at TEXT,
                revoked_at TEXT
            );

            CREATE TABLE IF NOT EXISTS cli_auth_codes (
                id TEXT PRIMARY KEY,
                code_hash TEXT NOT NULL UNIQUE,
                poll_hash TEXT NOT NULL UNIQUE,
                device_name TEXT NOT NULL,
                user_id TEXT REFERENCES users(id) ON DELETE CASCADE,
                expires_at TEXT NOT NULL,
                approved_at TEXT,
                claimed_at TEXT
            );

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                slug TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                deleted_at TEXT
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_projects_owner_slug_active
                ON projects(owner_id, slug) WHERE deleted_at IS NULL;

            CREATE TABLE IF NOT EXISTS threads (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                slug TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                paused INTEGER NOT NULL DEFAULT 0,
                last_seen_at TEXT,
                default_autonomy TEXT NOT NULL DEFAULT 'approve' CHECK (default_autonomy IN ('approve', 'auto')),
                default_max_turns INTEGER NOT NULL DEFAULT 6 CHECK (default_max_turns BETWEEN 0 AND 20),
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                deleted_at TEXT
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_threads_proj_slug_active
                ON threads(project_id, slug) WHERE deleted_at IS NULL;

            CREATE TABLE IF NOT EXISTS share_grants (
                id TEXT PRIMARY KEY,
                owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                grantee_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                scope TEXT NOT NULL CHECK (scope IN ('all_threads', 'project', 'thread')),
                project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
                thread_id TEXT REFERENCES threads(id) ON DELETE CASCADE,
                created_at TEXT NOT NULL,
                CHECK (
                    (scope = 'all_threads' AND project_id IS NULL AND thread_id IS NULL) OR
                    (scope = 'project' AND project_id IS NOT NULL AND thread_id IS NULL) OR
                    (scope = 'thread' AND thread_id IS NOT NULL)
                )
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_grants_all_threads
                ON share_grants(owner_id, grantee_id) WHERE scope = 'all_threads';
            CREATE UNIQUE INDEX IF NOT EXISTS idx_grants_project
                ON share_grants(owner_id, grantee_id, project_id) WHERE scope = 'project';
            CREATE UNIQUE INDEX IF NOT EXISTS idx_grants_thread
                ON share_grants(owner_id, grantee_id, thread_id) WHERE scope = 'thread';

            CREATE TABLE IF NOT EXISTS autonomy_overrides (
                id TEXT PRIMARY KEY,
                owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                peer_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                thread_id TEXT REFERENCES threads(id) ON DELETE CASCADE,
                mode TEXT NOT NULL CHECK (mode IN ('approve', 'auto')),
                max_turns INTEGER NOT NULL DEFAULT 6 CHECK (max_turns BETWEEN 0 AND 20),
                updated_at TEXT NOT NULL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_auto_peer
                ON autonomy_overrides(owner_id, peer_id) WHERE thread_id IS NULL;
            CREATE UNIQUE INDEX IF NOT EXISTS idx_auto_peer_thread
                ON autonomy_overrides(owner_id, peer_id, thread_id) WHERE thread_id IS NOT NULL;

            CREATE TABLE IF NOT EXISTS parleys (
                id TEXT PRIMARY KEY,
                requester_user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                requester_thread_id TEXT REFERENCES threads(id) ON DELETE SET NULL,
                target_thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
                subject TEXT NOT NULL,
                phase TEXT NOT NULL CHECK (phase IN ('draft_opening', 'open', 'working', 'resolved')),
                turn_owner TEXT NOT NULL CHECK (turn_owner IN ('requester', 'target')),
                auto_turns_used INTEGER NOT NULL DEFAULT 0,
                max_turns INTEGER NOT NULL DEFAULT 6,
                resolution_summary TEXT,
                resolved_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                parley_id TEXT NOT NULL REFERENCES parleys(id) ON DELETE CASCADE,
                seq INTEGER NOT NULL,
                author_user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                side TEXT NOT NULL CHECK (side IN ('requester', 'target')),
                state TEXT NOT NULL CHECK (state IN ('sent', 'draft')),
                hold_reason TEXT,
                source TEXT NOT NULL DEFAULT 'web',
                body TEXT NOT NULL,
                created_at TEXT NOT NULL,
                sent_at TEXT,
                UNIQUE(parley_id, seq)
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_messages_one_draft_per_side
                ON messages(parley_id, side) WHERE state = 'draft';

            CREATE TABLE IF NOT EXISTS watch_events (
                event_id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                parley_id TEXT NOT NULL REFERENCES parleys(id) ON DELETE CASCADE,
                msg_seq INTEGER NOT NULL,
                thread_address TEXT NOT NULL,
                project_slug TEXT NOT NULL,
                thread_slug TEXT NOT NULL,
                sender_username TEXT NOT NULL,
                subject TEXT NOT NULL,
                body TEXT NOT NULL,
                turn_count INTEGER NOT NULL,
                max_turns INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS push_subscriptions (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                endpoint TEXT NOT NULL UNIQUE,
                p256dh TEXT NOT NULL,
                auth TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS webhooks (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                url TEXT NOT NULL,
                events_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                last_status TEXT,
                last_error TEXT
            );

            CREATE TABLE IF NOT EXISTS feedback (
                id TEXT PRIMARY KEY,
                user_id TEXT REFERENCES users(id) ON DELETE SET NULL,
                kind TEXT NOT NULL CHECK (kind IN ('idea', 'bug', 'other')),
                text TEXT NOT NULL,
                done INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS audit_log (
                id TEXT PRIMARY KEY,
                actor_user_id TEXT REFERENCES users(id) ON DELETE SET NULL,
                action TEXT NOT NULL,
                target_type TEXT NOT NULL,
                target_id TEXT NOT NULL,
                detail_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            ",
        )?;
        // Idempotent column migration for existing databases
        let _ = conn.execute("ALTER TABLE users ADD COLUMN news_seen_at TEXT", []);

        // Relax legacy CHECK (max_turns BETWEEN 1 AND 20) -> BETWEEN 0 AND 20 (0 = unlimited)
        let threads_sql: Option<String> = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'threads'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if threads_sql
            .as_deref()
            .is_some_and(|s| s.contains("BETWEEN 1 AND 20"))
        {
            conn.execute_batch(
                "PRAGMA foreign_keys = OFF;
                 BEGIN;
                 CREATE TABLE threads_new (
                     id TEXT PRIMARY KEY,
                     project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                     slug TEXT NOT NULL,
                     title TEXT NOT NULL,
                     description TEXT NOT NULL DEFAULT '',
                     paused INTEGER NOT NULL DEFAULT 0,
                     last_seen_at TEXT,
                     default_autonomy TEXT NOT NULL DEFAULT 'approve' CHECK (default_autonomy IN ('approve', 'auto')),
                     default_max_turns INTEGER NOT NULL DEFAULT 6 CHECK (default_max_turns BETWEEN 0 AND 20),
                     created_at TEXT NOT NULL,
                     updated_at TEXT NOT NULL,
                     deleted_at TEXT
                 );
                 INSERT INTO threads_new SELECT * FROM threads;
                 DROP TABLE threads;
                 ALTER TABLE threads_new RENAME TO threads;
                 CREATE UNIQUE INDEX IF NOT EXISTS idx_threads_proj_slug_active
                     ON threads(project_id, slug) WHERE deleted_at IS NULL;
                 COMMIT;
                 PRAGMA foreign_keys = ON;",
            )?;
        }

        let auto_sql: Option<String> = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'autonomy_overrides'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if auto_sql
            .as_deref()
            .is_some_and(|s| s.contains("BETWEEN 1 AND 20"))
        {
            conn.execute_batch(
                "PRAGMA foreign_keys = OFF;
                 BEGIN;
                 CREATE TABLE autonomy_overrides_new (
                     id TEXT PRIMARY KEY,
                     owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                     peer_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                     thread_id TEXT REFERENCES threads(id) ON DELETE CASCADE,
                     mode TEXT NOT NULL CHECK (mode IN ('approve', 'auto')),
                     max_turns INTEGER NOT NULL DEFAULT 6 CHECK (max_turns BETWEEN 0 AND 20),
                     updated_at TEXT NOT NULL
                 );
                 INSERT INTO autonomy_overrides_new SELECT * FROM autonomy_overrides;
                 DROP TABLE autonomy_overrides;
                 ALTER TABLE autonomy_overrides_new RENAME TO autonomy_overrides;
                 CREATE UNIQUE INDEX IF NOT EXISTS idx_auto_peer
                     ON autonomy_overrides(owner_id, peer_id) WHERE thread_id IS NULL;
                 CREATE UNIQUE INDEX IF NOT EXISTS idx_auto_peer_thread
                     ON autonomy_overrides(owner_id, peer_id, thread_id) WHERE thread_id IS NOT NULL;
                 COMMIT;
                 PRAGMA foreign_keys = ON;",
            )?;
        }
        conn.execute_batch(include_str!("groups.sql"))?;
        Ok(())
    }

    /// Background retention sweep: purges resolved Parleys older than 14 days, watch_events older than 24h, and expired sessions/CLI codes.
    pub fn run_retention_sweep(&self) -> Result<(usize, usize)> {
        let conn = self.lock();
        let cutoff_resolved = fmt_dt(Utc::now() - Duration::days(RESOLVED_RETENTION_DAYS));
        let purged_parleys = conn.execute(
            "DELETE FROM parleys WHERE phase = 'resolved' AND resolved_at IS NOT NULL AND resolved_at < ?1",
            params![cutoff_resolved],
        )?;
        let cutoff_watch = fmt_dt(Utc::now() - Duration::hours(24));
        let pruned_events = conn.execute(
            "DELETE FROM watch_events WHERE created_at < ?1",
            params![cutoff_watch],
        )?;
        let now = fmt_dt(Utc::now());
        let _ = conn.execute("DELETE FROM sessions WHERE expires_at < ?1", params![now]);
        let _ = conn.execute(
            "DELETE FROM cli_auth_codes WHERE expires_at < ?1",
            params![now],
        );
        Ok((purged_parleys, pruned_events))
    }

    pub fn has_operator(&self) -> Result<bool> {
        let conn = self.lock();
        let cnt: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE is_operator = 1",
            [],
            |r| r.get(0),
        )?;
        Ok(cnt > 0)
    }

    pub fn create_user(&self, username: &str, is_operator: bool) -> Result<UserSummary> {
        match self.create_user_checked(username, is_operator)? {
            Ok(u) => Ok(u),
            Err(code) => Err(anyhow::anyhow!(code)),
        }
    }

    pub fn create_user_checked(
        &self,
        username: &str,
        is_operator: bool,
    ) -> Result<std::result::Result<UserSummary, &'static str>> {
        let conn = self.lock();
        let norm = username.trim().to_ascii_lowercase();
        let id = format!("usr_{}", Uuid::new_v4().simple());
        let now = Utc::now();
        match conn.execute(
            "INSERT INTO users (id, username, is_operator, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id, norm, i32::from(is_operator), fmt_dt(now)],
        ) {
            Ok(_) => Ok(Ok(UserSummary {
                id,
                username: norm,
                operator: is_operator,
                created_at: now,
            })),
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Ok(Err("username_taken"))
            }
            Err(e) => Err(e.into()),
        }
    }

    pub fn rename_user(
        &self,
        user_id: &str,
        new_username: &str,
    ) -> Result<std::result::Result<UserSummary, &'static str>> {
        let conn = self.lock();
        let norm = new_username.trim().to_ascii_lowercase();
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE LOWER(username) = LOWER(?1) AND id != ?2",
            params![norm, user_id],
            |r| r.get(0),
        )?;
        if exists > 0 {
            return Ok(Err("username_taken"));
        }
        match conn.execute(
            "UPDATE users SET username = ?1 WHERE id = ?2",
            params![norm, user_id],
        ) {
            Ok(0) => Ok(Err("not_found")),
            Ok(_) => {
                let user = conn.query_row(
                    "SELECT id, username, is_operator, created_at FROM users WHERE id = ?1",
                    params![user_id],
                    |r| {
                        Ok(UserSummary {
                            id: r.get(0)?,
                            username: r.get(1)?,
                            operator: r.get::<_, i32>(2)? != 0,
                            created_at: parse_dt(&r.get::<_, String>(3)?),
                        })
                    },
                )?;
                Ok(Ok(user))
            }
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Ok(Err("username_taken"))
            }
            Err(e) => Err(e.into()),
        }
    }

    pub fn get_news_seen(&self, user_id: &str) -> Result<Option<String>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT news_seen_at FROM users WHERE id = ?1",
                params![user_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten())
    }

    pub fn mark_news_seen(&self, user_id: &str, latest_date: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE users SET news_seen_at = ?1 WHERE id = ?2",
            params![latest_date, user_id],
        )?;
        Ok(())
    }

    pub fn add_feedback(&self, user_id: &str, kind: &str, text: &str) -> Result<String> {
        let conn = self.lock();
        let id = format!("fb_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO feedback (id, user_id, kind, text, done, created_at) VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![id, user_id, kind, text, fmt_dt(Utc::now())],
        )?;
        Ok(id)
    }

    pub fn list_feedback(&self) -> Result<Vec<FeedbackView>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT f.id, u.username, f.kind, f.text, f.done, f.created_at
             FROM feedback f
             LEFT JOIN users u ON u.id = f.user_id
             ORDER BY f.done ASC, f.created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(FeedbackView {
                    id: r.get(0)?,
                    user: r.get(1)?,
                    kind: r.get(2)?,
                    text: r.get(3)?,
                    done: r.get::<_, i32>(4)? != 0,
                    created_at: parse_dt(&r.get::<_, String>(5)?),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn set_feedback_done(&self, id: &str, done: bool) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "UPDATE feedback SET done = ?1 WHERE id = ?2",
            params![i32::from(done), id],
        )?;
        Ok(n > 0)
    }

    pub fn delete_feedback(&self, id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute("DELETE FROM feedback WHERE id = ?1", params![id])?;
        Ok(n > 0)
    }

    pub fn get_user_by_id(&self, id: &str) -> Result<Option<UserSummary>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT id, username, is_operator, created_at FROM users WHERE id = ?1",
                params![id],
                |r| {
                    Ok(UserSummary {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        operator: r.get::<_, i32>(2)? != 0,
                        created_at: parse_dt(&r.get::<_, String>(3)?),
                    })
                },
            )
            .optional()?)
    }

    pub fn get_user_by_username(&self, username: &str) -> Result<Option<UserSummary>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT id, username, is_operator, created_at FROM users WHERE LOWER(username) = LOWER(?1)",
                params![username.trim()],
                |r| {
                    Ok(UserSummary {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        operator: r.get::<_, i32>(2)? != 0,
                        created_at: parse_dt(&r.get::<_, String>(3)?),
                    })
                },
            )
            .optional()?)
    }

    pub fn list_users(&self) -> Result<Vec<UserSummary>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, username, is_operator, created_at FROM users ORDER BY created_at ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(UserSummary {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    operator: r.get::<_, i32>(2)? != 0,
                    created_at: parse_dt(&r.get::<_, String>(3)?),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_invite(
        &self,
        for_name: &str,
        is_operator: bool,
        created_by: Option<&str>,
        ttl: Duration,
    ) -> Result<(String, String, DateTime<Utc>)> {
        let conn = self.lock();
        let id = format!("inv_{}", Uuid::new_v4().simple());
        let code = random_token("", 18);
        let code_hash = sha256_hex(&code);
        let expires_at = Utc::now() + ttl;
        conn.execute(
            "INSERT INTO invites (id, code_hash, for_name, is_operator, created_by, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, code_hash, for_name, i32::from(is_operator), created_by, fmt_dt(expires_at)],
        )?;
        Ok((id, code, expires_at))
    }

    pub fn lookup_invite(
        &self,
        code: &str,
    ) -> Result<Option<(String, String, bool, Option<String>)>> {
        let conn = self.lock();
        let hash = sha256_hex(code);
        let now = fmt_dt(Utc::now());
        Ok(conn
            .query_row(
                "SELECT i.id, i.for_name, i.is_operator, u.username
                 FROM invites i
                 LEFT JOIN users u ON u.id = i.created_by
                 WHERE i.code_hash = ?1 AND i.used_at IS NULL AND i.revoked_at IS NULL AND i.expires_at > ?2",
                params![hash, now],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get::<_, i32>(2)? != 0,
                        r.get(3)?,
                    ))
                },
            )
            .optional()?)
    }

    pub fn mark_invite_used(&self, invite_id: &str, user_id: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE invites SET used_at = ?1, used_by = ?2 WHERE id = ?3",
            params![fmt_dt(Utc::now()), user_id, invite_id],
        )?;
        Ok(())
    }

    pub fn revoke_invite(&self, invite_id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "UPDATE invites SET revoked_at = ?1 WHERE id = ?2 AND used_at IS NULL AND revoked_at IS NULL",
            params![fmt_dt(Utc::now()), invite_id],
        )?;
        Ok(n > 0)
    }

    pub fn list_active_invites(&self) -> Result<Vec<(String, String, bool, DateTime<Utc>)>> {
        let conn = self.lock();
        let now = fmt_dt(Utc::now());
        let mut stmt = conn.prepare(
            "SELECT id, for_name, is_operator, expires_at FROM invites
             WHERE used_at IS NULL AND revoked_at IS NULL AND expires_at > ?1
             ORDER BY expires_at ASC",
        )?;
        let rows = stmt
            .query_map(params![now], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get::<_, i32>(2)? != 0,
                    parse_dt(&r.get::<_, String>(3)?),
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_reset(
        &self,
        user_id: &str,
        created_by: Option<&str>,
    ) -> Result<(String, String, DateTime<Utc>)> {
        let conn = self.lock();
        let id = format!("rst_{}", Uuid::new_v4().simple());
        let code = random_token("", 18);
        let code_hash = sha256_hex(&code);
        let expires_at = Utc::now() + Duration::hours(24);
        conn.execute(
            "INSERT INTO resets (id, code_hash, user_id, created_by, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, code_hash, user_id, created_by, fmt_dt(expires_at)],
        )?;
        Ok((id, code, expires_at))
    }

    pub fn lookup_reset(&self, code: &str) -> Result<Option<(String, String, String)>> {
        let conn = self.lock();
        let hash = sha256_hex(code);
        let now = fmt_dt(Utc::now());
        Ok(conn
            .query_row(
                "SELECT r.id, r.user_id, u.username
                 FROM resets r JOIN users u ON u.id = r.user_id
                 WHERE r.code_hash = ?1 AND r.used_at IS NULL AND r.expires_at > ?2",
                params![hash, now],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?)
    }

    pub fn mark_reset_used(&self, reset_id: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE resets SET used_at = ?1 WHERE id = ?2",
            params![fmt_dt(Utc::now()), reset_id],
        )?;
        Ok(())
    }

    pub fn create_session(&self, user_id: &str) -> Result<(String, DateTime<Utc>)> {
        let conn = self.lock();
        let id = format!("ses_{}", Uuid::new_v4().simple());
        let raw = random_token("pses_", 32);
        let hash = sha256_hex(&raw);
        let now = Utc::now();
        let expires = now + Duration::days(30);
        conn.execute(
            "INSERT INTO sessions (id, user_id, token_hash, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, user_id, hash, fmt_dt(now), fmt_dt(expires)],
        )?;
        Ok((raw, expires))
    }

    pub fn lookup_session(&self, raw_cookie: &str) -> Result<Option<(UserSummary, DateTime<Utc>)>> {
        let conn = self.lock();
        let hash = sha256_hex(raw_cookie);
        let now = fmt_dt(Utc::now());
        Ok(conn
            .query_row(
                "SELECT u.id, u.username, u.is_operator, u.created_at, s.expires_at
                 FROM sessions s JOIN users u ON u.id = s.user_id
                 WHERE s.token_hash = ?1 AND s.expires_at > ?2",
                params![hash, now],
                |r| {
                    Ok((
                        UserSummary {
                            id: r.get(0)?,
                            username: r.get(1)?,
                            operator: r.get::<_, i32>(2)? != 0,
                            created_at: parse_dt(&r.get::<_, String>(3)?),
                        },
                        parse_dt(&r.get::<_, String>(4)?),
                    ))
                },
            )
            .optional()?)
    }

    pub fn delete_session(&self, raw_cookie: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "DELETE FROM sessions WHERE token_hash = ?1",
            params![sha256_hex(raw_cookie)],
        )?;
        Ok(())
    }

    pub fn save_passkey(
        &self,
        user_id: &str,
        name: &str,
        credential_id: &str,
        passkey_json: &str,
    ) -> Result<String> {
        let conn = self.lock();
        let id = format!("pk_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO passkeys (id, user_id, name, credential_id, passkey_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                user_id,
                name,
                credential_id,
                passkey_json,
                fmt_dt(Utc::now())
            ],
        )?;
        Ok(id)
    }

    pub fn find_passkey_by_cred_id(
        &self,
        credential_id: &str,
    ) -> Result<Option<(String, String, String)>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT id, user_id, passkey_json FROM passkeys WHERE credential_id = ?1",
                params![credential_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?)
    }

    pub fn update_passkey_after_auth(&self, id: &str, passkey_json: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE passkeys SET passkey_json = ?1, last_used_at = ?2 WHERE id = ?3",
            params![passkey_json, fmt_dt(Utc::now()), id],
        )?;
        Ok(())
    }

    pub fn list_passkeys(&self, user_id: &str) -> Result<Vec<PasskeyView>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, created_at, last_used_at FROM passkeys WHERE user_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                Ok(PasskeyView {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: parse_dt(&r.get::<_, String>(2)?),
                    last_used_at: r.get::<_, Option<String>>(3)?.map(|s| parse_dt(&s)),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn delete_passkey(
        &self,
        user_id: &str,
        passkey_id: &str,
    ) -> Result<Result<bool, &'static str>> {
        let conn = self.lock();
        let cnt: i64 = conn.query_row(
            "SELECT COUNT(*) FROM passkeys WHERE user_id = ?1",
            params![user_id],
            |r| r.get(0),
        )?;
        if cnt <= 1 {
            return Ok(Err("cannot_remove_last_passkey"));
        }
        let n = conn.execute(
            "DELETE FROM passkeys WHERE id = ?1 AND user_id = ?2",
            params![passkey_id, user_id],
        )?;
        Ok(Ok(n > 0))
    }

    /// Generates a CSPRNG device token (`ply_...`), stores ONLY its SHA-256 hash in SQLite, returns plaintext once.
    pub fn create_device_token(&self, user_id: &str, name: &str) -> Result<(DeviceView, String)> {
        let conn = self.lock();
        let id = format!("dev_{}", Uuid::new_v4().simple());
        let raw = random_token("ply_", 32);
        let prefix = format!("{}...", &raw[..10]);
        let hash = sha256_hex(&raw);
        let now = Utc::now();
        conn.execute(
            "INSERT INTO device_tokens (id, user_id, name, prefix, token_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, user_id, name, prefix, hash, fmt_dt(now)],
        )?;
        Ok((
            DeviceView {
                id,
                name: name.to_string(),
                prefix,
                created_at: now,
                last_used_at: None,
            },
            raw,
        ))
    }

    pub fn lookup_device_token(&self, raw: &str) -> Result<Option<(UserSummary, String)>> {
        let conn = self.lock();
        let hash = sha256_hex(raw);
        let found: Option<(UserSummary, String)> = conn
            .query_row(
                "SELECT u.id, u.username, u.is_operator, u.created_at, d.id
                 FROM device_tokens d JOIN users u ON u.id = d.user_id
                 WHERE d.token_hash = ?1 AND d.revoked_at IS NULL",
                params![hash],
                |r| {
                    Ok((
                        UserSummary {
                            id: r.get(0)?,
                            username: r.get(1)?,
                            operator: r.get::<_, i32>(2)? != 0,
                            created_at: parse_dt(&r.get::<_, String>(3)?),
                        },
                        r.get(4)?,
                    ))
                },
            )
            .optional()?;
        if let Some((_, ref dev_id)) = found {
            let _ = conn.execute(
                "UPDATE device_tokens SET last_used_at = ?1 WHERE id = ?2",
                params![fmt_dt(Utc::now()), dev_id],
            );
        }
        Ok(found)
    }

    pub fn list_devices(&self, user_id: &str) -> Result<Vec<DeviceView>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, prefix, created_at, last_used_at FROM device_tokens
             WHERE user_id = ?1 AND revoked_at IS NULL ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                Ok(DeviceView {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    prefix: r.get(2)?,
                    created_at: parse_dt(&r.get::<_, String>(3)?),
                    last_used_at: r.get::<_, Option<String>>(4)?.map(|s| parse_dt(&s)),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn rename_device(&self, user_id: &str, device_id: &str, new_name: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "UPDATE device_tokens SET name = ?1 WHERE id = ?2 AND user_id = ?3 AND revoked_at IS NULL",
            params![new_name, device_id, user_id],
        )?;
        Ok(n > 0)
    }

    pub fn revoke_device(&self, user_id: &str, device_id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "UPDATE device_tokens SET revoked_at = ?1 WHERE id = ?2 AND user_id = ?3 AND revoked_at IS NULL",
            params![fmt_dt(Utc::now()), device_id, user_id],
        )?;
        Ok(n > 0)
    }

    pub fn start_cli_auth(&self, device_name: &str) -> Result<(String, String)> {
        let conn = self.lock();
        let id = format!("cli_{}", Uuid::new_v4().simple());
        let code = random_cli_code();
        let poll = random_token("poll_", 24);
        let expires = Utc::now() + Duration::minutes(10);
        conn.execute(
            "INSERT INTO cli_auth_codes (id, code_hash, poll_hash, device_name, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                sha256_hex(&code),
                sha256_hex(&poll),
                device_name,
                fmt_dt(expires)
            ],
        )?;
        Ok((code, poll))
    }

    pub fn approve_cli_auth(&self, code: &str, user_id: &str) -> Result<bool> {
        let conn = self.lock();
        let normalized = code.trim().to_ascii_uppercase();
        let now = fmt_dt(Utc::now());
        let n = conn.execute(
            "UPDATE cli_auth_codes SET user_id = ?1, approved_at = ?2
             WHERE code_hash = ?3 AND approved_at IS NULL AND claimed_at IS NULL AND expires_at > ?2",
            params![user_id, now, sha256_hex(&normalized)],
        )?;
        Ok(n > 0)
    }

    /// Atomically claims an approved CLI auth request and mints the device token in memory (zero plaintext in SQLite).
    pub fn poll_cli_auth(&self, poll_token: &str) -> Result<Option<String>> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let now = fmt_dt(Utc::now());
        let row: Option<(
            String,
            Option<String>,
            String,
            Option<String>,
            Option<String>,
        )> = tx
            .query_row(
                "SELECT id, user_id, device_name, approved_at, claimed_at
                 FROM cli_auth_codes WHERE poll_hash = ?1 AND expires_at > ?2",
                params![sha256_hex(poll_token), now],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;

        let Some((id, Some(user_id), device_name, Some(_approved), None)) = row else {
            return Ok(None);
        };

        let updated = tx.execute(
            "UPDATE cli_auth_codes SET claimed_at = ?1 WHERE id = ?2 AND claimed_at IS NULL",
            params![now, id],
        )?;
        if updated == 0 {
            return Ok(None);
        }

        let dev_id = format!("dev_{}", Uuid::new_v4().simple());
        let raw = random_token("ply_", 32);
        let prefix = format!("{}...", &raw[..10]);
        tx.execute(
            "INSERT INTO device_tokens (id, user_id, name, prefix, token_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![dev_id, user_id, device_name, prefix, sha256_hex(&raw), now],
        )?;
        tx.commit()?;
        Ok(Some(raw))
    }

    pub fn upsert_project(&self, owner_id: &str, slug: &str, description: &str) -> Result<String> {
        let conn = self.lock();
        let now = fmt_dt(Utc::now());
        if let Some(id) = conn
            .query_row(
                "SELECT id FROM projects WHERE owner_id = ?1 AND slug = ?2 AND deleted_at IS NULL",
                params![owner_id, slug],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            conn.execute(
                "UPDATE projects SET description = ?1, updated_at = ?2 WHERE id = ?3",
                params![description, now, id],
            )?;
            return Ok(id);
        }
        let id = format!("prj_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO projects (id, owner_id, slug, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id, owner_id, slug, description, now],
        )?;
        Ok(id)
    }

    pub fn soft_delete_project(&self, owner_id: &str, slug: &str) -> Result<bool> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let now = fmt_dt(Utc::now());
        let proj_id: Option<String> = tx
            .query_row(
                "SELECT id FROM projects WHERE owner_id = ?1 AND slug = ?2 AND deleted_at IS NULL",
                params![owner_id, slug],
                |r| r.get(0),
            )
            .optional()?;
        let Some(proj_id) = proj_id else {
            return Ok(false);
        };
        tx.execute(
            "UPDATE threads SET deleted_at = ?1, updated_at = ?1 WHERE project_id = ?2 AND deleted_at IS NULL",
            params![now, proj_id],
        )?;
        tx.execute(
            "UPDATE projects SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, proj_id],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn upsert_thread(
        &self,
        owner_id: &str,
        owner_username: &str,
        project_slug: &str,
        thread_slug: &str,
        title: &str,
        description: &str,
        default_autonomy: Option<AutonomyMode>,
        default_max_turns: Option<i64>,
    ) -> Result<ThreadView> {
        let project_id = self.upsert_project(owner_id, project_slug, "")?;
        let conn = self.lock();
        let now = Utc::now();
        let now_s = fmt_dt(now);

        let existing: Option<(String, bool, Option<String>, String, i64)> = conn
            .query_row(
                "SELECT id, paused, last_seen_at, default_autonomy, default_max_turns FROM threads WHERE project_id = ?1 AND slug = ?2 AND deleted_at IS NULL",
                params![project_id, thread_slug],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get::<_, i32>(1)? != 0,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                    ))
                },
            )
            .optional()?;

        let (id, paused, last_seen_at, effective_auto, effective_max) = if let Some((
            id,
            paused,
            seen,
            cur_auto,
            cur_max,
        )) = existing
        {
            let effective_auto = default_autonomy
                .unwrap_or_else(|| AutonomyMode::parse(&cur_auto).unwrap_or(AutonomyMode::Approve));
            let effective_max = default_max_turns.unwrap_or(cur_max);
            conn.execute(
                    "UPDATE threads SET title = ?1, description = ?2, default_autonomy = ?3, default_max_turns = ?4, updated_at = ?5 WHERE id = ?6",
                    params![
                        title,
                        description,
                        effective_auto.as_str(),
                        effective_max,
                        now_s,
                        id
                    ],
                )?;
            (
                id,
                paused,
                seen.map(|s| parse_dt(&s)),
                effective_auto,
                effective_max,
            )
        } else {
            let count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM threads t JOIN projects p ON p.id = t.project_id WHERE p.owner_id = ?1 AND t.deleted_at IS NULL",
                    params![owner_id],
                    |r| r.get(0),
                )?;
            if count >= parley_core::MAX_THREADS_PER_USER {
                anyhow::bail!(
                    "Maximum active threads per user ({}) reached",
                    parley_core::MAX_THREADS_PER_USER
                );
            }
            let effective_auto = default_autonomy.unwrap_or(AutonomyMode::Approve);
            let effective_max = default_max_turns.unwrap_or(parley_core::DEFAULT_MAX_TURNS);
            let id = format!("thr_{}", Uuid::new_v4().simple());
            conn.execute(
                    "INSERT INTO threads (id, project_id, slug, title, description, default_autonomy, default_max_turns, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                    params![
                        id,
                        project_id,
                        thread_slug,
                        title,
                        description,
                        effective_auto.as_str(),
                        effective_max,
                        now_s
                    ],
                )?;
            (id, false, None, effective_auto, effective_max)
        };

        Ok(ThreadView {
            id,
            owner: owner_username.to_string(),
            project: project_slug.to_string(),
            slug: thread_slug.to_string(),
            address: format!("{owner_username}/{project_slug}/{thread_slug}"),
            title: title.to_string(),
            description: description.to_string(),
            paused,
            availability: compute_availability(paused, last_seen_at),
            default_autonomy: effective_auto,
            default_max_turns: effective_max,
            last_seen_at,
        })
    }

    pub fn update_thread_fields(
        &self,
        owner_id: &str,
        owner_username: &str,
        project_slug: &str,
        thread_slug: &str,
        title: Option<&str>,
        description: Option<&str>,
        paused: Option<bool>,
        default_autonomy: Option<AutonomyMode>,
        default_max_turns: Option<i64>,
    ) -> Result<Option<ThreadView>> {
        let conn = self.lock();
        let row: Option<(String, String, String, bool, Option<String>, String, i64)> = conn
            .query_row(
                "SELECT t.id, t.title, t.description, t.paused, t.last_seen_at, t.default_autonomy, t.default_max_turns
                 FROM threads t JOIN projects p ON p.id = t.project_id
                 WHERE p.owner_id = ?1 AND p.slug = ?2 AND t.slug = ?3 AND p.deleted_at IS NULL AND t.deleted_at IS NULL",
                params![owner_id, project_slug, thread_slug],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get::<_, i32>(3)? != 0,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, cur_title, cur_desc, cur_paused, cur_seen, cur_auto, cur_max)) = row else {
            return Ok(None);
        };
        let new_title = title.unwrap_or(&cur_title);
        let new_desc = description.unwrap_or(&cur_desc);
        let new_paused = paused.unwrap_or(cur_paused);
        let new_auto = default_autonomy
            .or_else(|| AutonomyMode::parse(&cur_auto))
            .unwrap_or(AutonomyMode::Approve);
        let new_max = default_max_turns.unwrap_or(cur_max);

        conn.execute(
            "UPDATE threads SET title = ?1, description = ?2, paused = ?3, default_autonomy = ?4, default_max_turns = ?5, updated_at = ?6 WHERE id = ?7",
            params![new_title, new_desc, i32::from(new_paused), new_auto.as_str(), new_max, fmt_dt(Utc::now()), id],
        )?;
        let seen = cur_seen.map(|s| parse_dt(&s));
        Ok(Some(ThreadView {
            id,
            owner: owner_username.to_string(),
            project: project_slug.to_string(),
            slug: thread_slug.to_string(),
            address: format!("{owner_username}/{project_slug}/{thread_slug}"),
            title: new_title.to_string(),
            description: new_desc.to_string(),
            paused: new_paused,
            availability: compute_availability(new_paused, seen),
            default_autonomy: new_auto,
            default_max_turns: new_max,
            last_seen_at: seen,
        }))
    }

    pub fn find_owned_thread_id(
        &self,
        owner_id: &str,
        project_slug: &str,
        thread_slug: &str,
    ) -> Result<Option<String>> {
        let conn = self.lock();
        conn.query_row(
            "SELECT t.id FROM threads t
             JOIN projects p ON p.id = t.project_id
             WHERE p.owner_id = ?1 AND p.slug = ?2 AND t.slug = ?3
               AND p.deleted_at IS NULL AND t.deleted_at IS NULL",
            params![owner_id, project_slug, thread_slug],
            |r| r.get(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_thread_grantee_ids(&self, owner_id: &str, thread_id: &str) -> Result<Vec<String>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT DISTINCT g.grantee_id
             FROM share_grants g
             JOIN threads t ON t.id = ?2 AND t.deleted_at IS NULL
             JOIN projects p ON p.id = t.project_id AND p.owner_id = ?1 AND p.deleted_at IS NULL
             WHERE g.owner_id = ?1
               AND g.grantee_id != ?1
               AND (
                   g.scope = 'all_threads'
                   OR (g.scope = 'project' AND g.project_id = t.project_id)
                   OR (g.scope = 'thread' AND g.thread_id = ?2)
               )",
        )?;
        let rows = stmt
            .query_map(params![owner_id, thread_id], |r| r.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        Ok(rows)
    }

    pub fn list_project_grantee_ids(
        &self,
        owner_id: &str,
        project_slug: &str,
    ) -> Result<Vec<String>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT DISTINCT g.grantee_id
             FROM share_grants g
             JOIN projects p ON p.owner_id = ?1 AND p.slug = ?2 AND p.deleted_at IS NULL
             WHERE g.owner_id = ?1
               AND g.grantee_id != ?1
               AND (
                   g.scope = 'all_threads'
                   OR (g.scope = 'project' AND g.project_id = p.id)
                   OR (g.scope = 'thread' AND g.thread_id IN (
                       SELECT id FROM threads WHERE project_id = p.id AND deleted_at IS NULL
                   ))
               )",
        )?;
        let rows = stmt
            .query_map(params![owner_id, project_slug], |r| r.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        Ok(rows)
    }

    pub fn soft_delete_thread(
        &self,
        owner_id: &str,
        project_slug: &str,
        thread_slug: &str,
    ) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "UPDATE threads SET deleted_at = ?1, updated_at = ?1
             WHERE id IN (
                SELECT t.id FROM threads t JOIN projects p ON p.id = t.project_id
                WHERE p.owner_id = ?2 AND p.slug = ?3 AND t.slug = ?4 AND t.deleted_at IS NULL
             )",
            params![fmt_dt(Utc::now()), owner_id, project_slug, thread_slug],
        )?;
        Ok(n > 0)
    }

    pub fn heartbeat_threads(&self, owner_id: &str, addresses: &[String]) -> Result<usize> {
        let conn = self.lock();
        let now = fmt_dt(Utc::now());
        let mut count = 0;
        for addr in addresses {
            let parts: Vec<&str> = addr.split('/').collect();
            let (proj, th) = match parts.as_slice() {
                [p, t] => (*p, *t),
                [_, p, t] => (*p, *t),
                _ => continue,
            };
            let n = conn.execute(
                "UPDATE threads SET last_seen_at = ?1
                 WHERE id IN (
                    SELECT t.id FROM threads t JOIN projects p ON p.id = t.project_id
                    WHERE p.owner_id = ?2 AND p.slug = ?3 AND t.slug = ?4 AND p.deleted_at IS NULL AND t.deleted_at IS NULL
                 )",
                params![now, owner_id, proj, th],
            )?;
            count += n;
        }
        Ok(count)
    }

    pub fn list_my_projects(
        &self,
        owner_id: &str,
        owner_username: &str,
    ) -> Result<Vec<ProjectWithThreads>> {
        let conn = self.lock();
        let mut p_stmt = conn.prepare(
            "SELECT id, slug, description FROM projects WHERE owner_id = ?1 AND deleted_at IS NULL ORDER BY slug ASC",
        )?;
        let projs: Vec<(String, String, String)> = p_stmt
            .query_map(params![owner_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(projs.len());
        let mut t_stmt = conn.prepare(
            "SELECT id, slug, title, description, paused, last_seen_at, default_autonomy, default_max_turns
             FROM threads WHERE project_id = ?1 AND deleted_at IS NULL ORDER BY slug ASC",
        )?;
        for (pid, pslug, pdesc) in projs {
            let threads = t_stmt
                .query_map(params![pid], |r| {
                    let tslug: String = r.get(1)?;
                    let paused = r.get::<_, i32>(4)? != 0;
                    let seen = r.get::<_, Option<String>>(5)?.map(|s| parse_dt(&s));
                    Ok(ThreadView {
                        id: r.get(0)?,
                        owner: owner_username.to_string(),
                        project: pslug.clone(),
                        address: format!("{owner_username}/{pslug}/{tslug}"),
                        slug: tslug,
                        title: r.get(2)?,
                        description: r.get(3)?,
                        paused,
                        availability: compute_availability(paused, seen),
                        default_autonomy: AutonomyMode::parse(&r.get::<_, String>(6)?)
                            .unwrap_or(AutonomyMode::Approve),
                        default_max_turns: r.get(7)?,
                        last_seen_at: seen,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            out.push(ProjectWithThreads {
                id: pid,
                slug: pslug,
                description: pdesc,
                threads,
            });
        }
        Ok(out)
    }

    pub fn set_share_grant(
        &self,
        owner_id: &str,
        grantee_id: &str,
        scope: ShareScope,
        project_slug: Option<&str>,
        thread_slug: Option<&str>,
        allow: bool,
    ) -> Result<()> {
        let conn = self.lock();
        let (project_id, thread_id) = match scope {
            ShareScope::AllThreads => (None, None),
            ShareScope::Project => {
                let ps = project_slug.ok_or_else(|| anyhow::anyhow!("project required"))?;
                let pid: String = conn
                    .query_row(
                        "SELECT id FROM projects WHERE owner_id = ?1 AND slug = ?2 AND deleted_at IS NULL",
                        params![owner_id, ps],
                        |r| r.get(0),
                    )
                    .map_err(|_| anyhow::anyhow!("Project '{}' not found", ps))?;
                (Some(pid), None)
            }
            ShareScope::Thread => {
                let ps = project_slug.ok_or_else(|| anyhow::anyhow!("project required"))?;
                let ts = thread_slug.ok_or_else(|| anyhow::anyhow!("thread required"))?;
                let (pid, tid): (String, String) = conn
                    .query_row(
                        "SELECT p.id, t.id FROM threads t JOIN projects p ON p.id = t.project_id
                         WHERE p.owner_id = ?1 AND p.slug = ?2 AND t.slug = ?3 AND p.deleted_at IS NULL AND t.deleted_at IS NULL",
                        params![owner_id, ps, ts],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .map_err(|_| anyhow::anyhow!("Thread '{}/{}' not found", ps, ts))?;
                (Some(pid), Some(tid))
            }
        };

        if allow {
            let id = format!("grt_{}", Uuid::new_v4().simple());
            conn.execute(
                "INSERT OR IGNORE INTO share_grants (id, owner_id, grantee_id, scope, project_id, thread_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, owner_id, grantee_id, scope.as_str(), project_id, thread_id, fmt_dt(Utc::now())],
            )?;
        } else {
            match scope {
                ShareScope::AllThreads => {
                    conn.execute(
                        "DELETE FROM share_grants WHERE owner_id = ?1 AND grantee_id = ?2 AND scope = 'all_threads'",
                        params![owner_id, grantee_id],
                    )?;
                }
                ShareScope::Project => {
                    conn.execute(
                        "DELETE FROM share_grants WHERE owner_id = ?1 AND grantee_id = ?2 AND scope = 'project' AND project_id = ?3",
                        params![owner_id, grantee_id, project_id],
                    )?;
                }
                ShareScope::Thread => {
                    conn.execute(
                        "DELETE FROM share_grants WHERE owner_id = ?1 AND grantee_id = ?2 AND scope = 'thread' AND thread_id = ?3",
                        params![owner_id, grantee_id, thread_id],
                    )?;
                }
            }
        }
        Ok(())
    }

    pub fn has_thread_access(&self, requester_id: &str, target_thread_id: &str) -> Result<bool> {
        let conn = self.lock();
        let info: Option<(String, String)> = conn
            .query_row(
                "SELECT p.owner_id, t.project_id FROM threads t JOIN projects p ON p.id = t.project_id
                 WHERE t.id = ?1 AND t.deleted_at IS NULL AND p.deleted_at IS NULL",
                params![target_thread_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((owner_id, project_id)) = info else {
            return Ok(false);
        };
        if owner_id == requester_id {
            return Ok(true);
        }
        let granted: i64 = conn.query_row(
            "SELECT COUNT(*) FROM share_grants
             WHERE owner_id = ?1 AND grantee_id = ?2 AND (
                scope = 'all_threads'
                OR (scope = 'project' AND project_id = ?3)
                OR (scope = 'thread' AND thread_id = ?4)
             )",
            params![owner_id, requester_id, project_id, target_thread_id],
            |r| r.get(0),
        )?;
        Ok(granted > 0)
    }

    pub fn discover_threads(
        &self,
        caller_id: &str,
        owner_filter: Option<&str>,
        project_filter: Option<&str>,
        query_filter: Option<&str>,
    ) -> Result<Vec<ThreadView>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT DISTINCT t.id, u.username, p.slug, t.slug, t.title, t.description, t.paused, t.last_seen_at, t.default_autonomy, t.default_max_turns
             FROM threads t
             JOIN projects p ON p.id = t.project_id
             JOIN users u ON u.id = p.owner_id
             JOIN share_grants g ON g.owner_id = p.owner_id AND g.grantee_id = ?1
             WHERE t.deleted_at IS NULL AND p.deleted_at IS NULL
               AND p.owner_id != ?1
               AND (
                   g.scope = 'all_threads'
                   OR (g.scope = 'project' AND g.project_id = p.id)
                   OR (g.scope = 'thread' AND g.thread_id = t.id)
               )
             ORDER BY u.username ASC, p.slug ASC, t.slug ASC",
        )?;
        let q_low = query_filter.map(|q| q.to_ascii_lowercase());
        let rows = stmt
            .query_map(params![caller_id], |r| {
                let owner: String = r.get(1)?;
                let project: String = r.get(2)?;
                let slug: String = r.get(3)?;
                let paused = r.get::<_, i32>(6)? != 0;
                let seen = r.get::<_, Option<String>>(7)?.map(|s| parse_dt(&s));
                Ok(ThreadView {
                    id: r.get(0)?,
                    address: format!("{owner}/{project}/{slug}"),
                    owner,
                    project,
                    slug,
                    title: r.get(4)?,
                    description: r.get(5)?,
                    paused,
                    availability: compute_availability(paused, seen),
                    default_autonomy: AutonomyMode::parse(&r.get::<_, String>(8)?)
                        .unwrap_or(AutonomyMode::Approve),
                    default_max_turns: r.get(9)?,
                    last_seen_at: seen,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(rows
            .into_iter()
            .filter(|t| {
                if let Some(o) = owner_filter
                    && t.owner != o
                {
                    return false;
                }
                if let Some(p) = project_filter
                    && t.project != p
                {
                    return false;
                }
                if let Some(ref q) = q_low {
                    let hay = format!("{} {} {} {}", t.address, t.title, t.description, t.owner)
                        .to_ascii_lowercase();
                    if !hay.contains(q) {
                        return false;
                    }
                }
                true
            })
            .collect())
    }

    pub fn set_autonomy_override(
        &self,
        owner_id: &str,
        peer_id: &str,
        project_slug: Option<&str>,
        thread_slug: Option<&str>,
        mode: Option<AutonomyMode>,
        max_turns: i64,
    ) -> Result<()> {
        let conn = self.lock();
        let thread_id: Option<String> = match (project_slug, thread_slug) {
            (Some(ps), Some(ts)) => {
                let tid: String = conn
                    .query_row(
                        "SELECT t.id FROM threads t JOIN projects p ON p.id = t.project_id
                         WHERE p.owner_id = ?1 AND p.slug = ?2 AND t.slug = ?3 AND p.deleted_at IS NULL AND t.deleted_at IS NULL",
                        params![owner_id, ps, ts],
                        |r| r.get(0),
                    )
                    .map_err(|_| anyhow::anyhow!("Thread '{ps}/{ts}' not found"))?;
                Some(tid)
            }
            _ => None,
        };

        if let Some(m) = mode {
            let now = fmt_dt(Utc::now());
            if let Some(ref tid) = thread_id {
                let exists: Option<String> = conn
                    .query_row(
                        "SELECT id FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id = ?3",
                        params![owner_id, peer_id, tid],
                        |r| r.get(0),
                    )
                    .optional()?;
                if let Some(id) = exists {
                    conn.execute(
                        "UPDATE autonomy_overrides SET mode = ?1, max_turns = ?2, updated_at = ?3 WHERE id = ?4",
                        params![m.as_str(), max_turns, now, id],
                    )?;
                } else {
                    conn.execute(
                        "INSERT INTO autonomy_overrides (id, owner_id, peer_id, thread_id, mode, max_turns, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![format!("aut_{}", Uuid::new_v4().simple()), owner_id, peer_id, tid, m.as_str(), max_turns, now],
                    )?;
                }
            } else {
                let exists: Option<String> = conn
                    .query_row(
                        "SELECT id FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id IS NULL",
                        params![owner_id, peer_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if let Some(id) = exists {
                    conn.execute(
                        "UPDATE autonomy_overrides SET mode = ?1, max_turns = ?2, updated_at = ?3 WHERE id = ?4",
                        params![m.as_str(), max_turns, now, id],
                    )?;
                } else {
                    conn.execute(
                        "INSERT INTO autonomy_overrides (id, owner_id, peer_id, thread_id, mode, max_turns, updated_at)
                         VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6)",
                        params![format!("aut_{}", Uuid::new_v4().simple()), owner_id, peer_id, m.as_str(), max_turns, now],
                    )?;
                }
            }
        } else if let Some(ref tid) = thread_id {
            conn.execute(
                "DELETE FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id = ?3",
                params![owner_id, peer_id, tid],
            )?;
        } else {
            conn.execute(
                "DELETE FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id IS NULL",
                params![owner_id, peer_id],
            )?;
        }
        Ok(())
    }

    pub fn effective_autonomy(
        &self,
        target_thread_id: &str,
        peer_id: &str,
    ) -> Result<EffectiveAutonomy> {
        let conn = self.lock();
        let (owner_id, t_mode, t_max): (String, String, i64) = conn.query_row(
            "SELECT p.owner_id, t.default_autonomy, t.default_max_turns
             FROM threads t JOIN projects p ON p.id = t.project_id WHERE t.id = ?1",
            params![target_thread_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let thread_peer: Option<(AutonomyMode, i64)> = conn
            .query_row(
                "SELECT mode, max_turns FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id = ?3",
                params![owner_id, peer_id, target_thread_id],
                |r| {
                    Ok((
                        AutonomyMode::parse(&r.get::<_, String>(0)?).unwrap_or(AutonomyMode::Approve),
                        r.get(1)?,
                    ))
                },
            )
            .optional()?;
        let owner_peer: Option<(AutonomyMode, i64)> = conn
            .query_row(
                "SELECT mode, max_turns FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id IS NULL",
                params![owner_id, peer_id],
                |r| {
                    Ok((
                        AutonomyMode::parse(&r.get::<_, String>(0)?).unwrap_or(AutonomyMode::Approve),
                        r.get(1)?,
                    ))
                },
            )
            .optional()?;
        let thread_default = Some((
            AutonomyMode::parse(&t_mode).unwrap_or(AutonomyMode::Approve),
            t_max,
        ));
        Ok(resolve_autonomy(thread_peer, owner_peer, thread_default))
    }

    pub fn get_sharing_matrix(&self, owner_id: &str) -> Result<Vec<PeerSharingEntry>> {
        let conn = self.lock();
        let mut u_stmt =
            conn.prepare("SELECT id, username FROM users WHERE id != ?1 ORDER BY username ASC")?;
        let peers: Vec<(String, String)> = u_stmt
            .query_map(params![owner_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut out = Vec::with_capacity(peers.len());
        for (pid, uname) in peers {
            let all_threads: bool = conn.query_row(
                "SELECT COUNT(*) FROM share_grants WHERE owner_id = ?1 AND grantee_id = ?2 AND scope = 'all_threads'",
                params![owner_id, pid],
                |r| Ok(r.get::<_, i64>(0)? > 0),
            )?;
            let mut ps = conn.prepare(
                "SELECT p.slug FROM share_grants g JOIN projects p ON p.id = g.project_id
                 WHERE g.owner_id = ?1 AND g.grantee_id = ?2 AND g.scope = 'project' AND p.deleted_at IS NULL",
            )?;
            let projects: Vec<String> = ps
                .query_map(params![owner_id, pid], |r| r.get(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;

            let mut ts = conn.prepare(
                "SELECT p.slug || '/' || t.slug FROM share_grants g
                 JOIN threads t ON t.id = g.thread_id
                 JOIN projects p ON p.id = t.project_id
                 WHERE g.owner_id = ?1 AND g.grantee_id = ?2 AND g.scope = 'thread' AND t.deleted_at IS NULL AND p.deleted_at IS NULL",
            )?;
            let threads: Vec<String> = ts
                .query_map(params![owner_id, pid], |r| r.get(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;

            let ov: Option<(String, i64)> = conn
                .query_row(
                    "SELECT mode, max_turns FROM autonomy_overrides WHERE owner_id = ?1 AND peer_id = ?2 AND thread_id IS NULL",
                    params![owner_id, pid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (autonomy, max_turns) =
                ov.unwrap_or_else(|| ("inherit".to_string(), DEFAULT_MAX_TURNS));

            out.push(PeerSharingEntry {
                username: uname,
                all_threads,
                projects,
                threads,
                autonomy,
                max_turns,
            });
        }
        Ok(out)
    }

    pub fn find_thread_by_address(
        &self,
        owner_username: &str,
        project_slug: &str,
        thread_slug: &str,
    ) -> Result<Option<(String, String, bool)>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT t.id, p.owner_id, t.paused
                 FROM threads t
                 JOIN projects p ON p.id = t.project_id
                 JOIN users u ON u.id = p.owner_id
                 WHERE u.username = ?1 AND p.slug = ?2 AND t.slug = ?3 AND p.deleted_at IS NULL AND t.deleted_at IS NULL",
                params![owner_username, project_slug, thread_slug],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i32>(2)? != 0)),
            )
            .optional()?)
    }

    pub fn open_parley(
        &self,
        requester_id: &str,
        requester_thread_id: Option<&str>,
        target_thread_id: &str,
        subject: &str,
        body: &str,
        draft_only: bool,
        source: &str,
    ) -> Result<(String, i64, Option<WatchDispatchEvent>)> {
        let eff = self.effective_autonomy(target_thread_id, requester_id)?;
        let mut conn = self.lock();
        let tx = conn.transaction()?;

        let (target_owner_id, proj_slug, thread_slug, target_owner_username): (String, String, String, String) = tx
            .query_row(
                "SELECT p.owner_id, p.slug, t.slug, u.username
                 FROM threads t JOIN projects p ON p.id = t.project_id JOIN users u ON u.id = p.owner_id
                 WHERE t.id = ?1",
                params![target_thread_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
        let requester_username: String = tx.query_row(
            "SELECT username FROM users WHERE id = ?1",
            params![requester_id],
            |r| r.get(0),
        )?;

        let open_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM parleys pr
             JOIN threads t ON t.id = pr.target_thread_id
             JOIN projects p ON p.id = t.project_id
             WHERE pr.requester_user_id = ?1 AND p.owner_id = ?2 AND pr.phase != 'resolved'",
            params![requester_id, target_owner_id],
            |r| r.get(0),
        )?;
        if open_count >= parley_core::MAX_OPEN_PARLEYS_PER_PAIR {
            anyhow::bail!(
                "Open Parley limit ({}) reached for this peer",
                parley_core::MAX_OPEN_PARLEYS_PER_PAIR
            );
        }

        let parley_id = format!("par_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let msg_id = format!("msg_{}", Uuid::new_v4().simple());
        let now = fmt_dt(Utc::now());

        let (phase, turn_owner, msg_state, hold_reason, sent_at) = if draft_only {
            (
                ParleyPhase::DraftOpening,
                Side::Requester,
                MessageState::Draft,
                Some(HoldReason::DraftRequested.as_str()),
                None,
            )
        } else {
            (
                ParleyPhase::Open,
                Side::Target,
                MessageState::Sent,
                None,
                Some(now.clone()),
            )
        };

        tx.execute(
            "INSERT INTO parleys (id, requester_user_id, requester_thread_id, target_thread_id, subject, phase, turn_owner, auto_turns_used, max_turns, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?9)",
            params![parley_id, requester_id, requester_thread_id, target_thread_id, subject, phase.as_str(), turn_owner.as_str(), eff.max_turns, now],
        )?;

        tx.execute(
            "INSERT INTO messages (id, parley_id, seq, author_user_id, side, state, hold_reason, source, body, created_at, sent_at)
             VALUES (?1, ?2, 1, ?3, 'requester', ?4, ?5, ?6, ?7, ?8, ?9)",
            params![msg_id, parley_id, requester_id, msg_state.as_str(), hold_reason, source, body, now, sent_at],
        )?;

        let dispatch = if !draft_only && target_owner_id != requester_id {
            let thread_address = format!("{target_owner_username}/{proj_slug}/{thread_slug}");
            tx.execute(
                "INSERT INTO watch_events (user_id, parley_id, msg_seq, thread_address, project_slug, thread_slug, sender_username, subject, body, turn_count, max_turns, created_at)
                 VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10)",
                params![target_owner_id, parley_id, thread_address, proj_slug, thread_slug, requester_username, subject, body, eff.max_turns, now],
            )?;
            let event_id = tx.last_insert_rowid();
            Some(WatchDispatchEvent {
                event_id,
                parley_id: parley_id.clone(),
                msg_seq: 1,
                thread_address,
                project: proj_slug,
                thread: thread_slug,
                sender: requester_username,
                subject: subject.to_string(),
                body: body.to_string(),
                turn_count: 0,
                max_turns: eff.max_turns,
            })
        } else {
            None
        };

        tx.commit()?;
        Ok((parley_id, 1, dispatch))
    }

    pub fn get_parley_detail(
        &self,
        viewer_id: &str,
        parley_id: &str,
    ) -> Result<Option<ParleyDetail>> {
        let conn = self.lock();
        let row: Option<(
            String,
            String,
            Option<String>,
            String,
            String,
            String,
            String,
            i64,
            i64,
            Option<String>,
            Option<String>,
            String,
            String,
            String,
            String,
            String,
            String,
            bool,
            Option<String>,
        )> = conn
            .query_row(
                "SELECT pr.id, pr.requester_user_id, pr.requester_thread_id, pr.target_thread_id,
                        pr.subject, pr.phase, pr.turn_owner, pr.auto_turns_used, pr.max_turns,
                        pr.resolution_summary, pr.resolved_at, pr.updated_at,
                        ru.username, tu.id, tu.username, p.slug, t.slug, t.paused, t.last_seen_at
                 FROM parleys pr
                 JOIN users ru ON ru.id = pr.requester_user_id
                 JOIN threads t ON t.id = pr.target_thread_id
                 JOIN projects p ON p.id = t.project_id
                 JOIN users tu ON tu.id = p.owner_id
                 WHERE pr.id = ?1",
                params![parley_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                        r.get(11)?,
                        r.get(12)?,
                        r.get(13)?,
                        r.get(14)?,
                        r.get(15)?,
                        r.get(16)?,
                        r.get::<_, i32>(17)? != 0,
                        r.get(18)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            id,
            req_uid,
            req_tid,
            target_tid,
            subject,
            phase_s,
            turn_s,
            auto_turns,
            max_turns,
            res_sum,
            res_at,
            updated_s,
            req_uname,
            target_uid,
            target_uname,
            proj_slug,
            thread_slug,
            paused,
            last_seen_s,
        )) = row
        else {
            return Ok(None);
        };

        let viewer_side = if viewer_id == target_uid {
            Side::Target
        } else if viewer_id == req_uid {
            Side::Requester
        } else {
            return Ok(None);
        };

        let phase = ParleyPhase::parse(&phase_s).unwrap_or(ParleyPhase::Open);
        if viewer_side == Side::Target && phase == ParleyPhase::DraftOpening {
            return Ok(None);
        }
        let turn_owner = Side::parse(&turn_s).unwrap_or(Side::Target);

        let requester_thread = if let Some(rtid) = req_tid {
            conn.query_row(
                "SELECT u.username || '/' || p.slug || '/' || t.slug
                 FROM threads t JOIN projects p ON p.id = t.project_id JOIN users u ON u.id = p.owner_id
                 WHERE t.id = ?1",
                params![rtid],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        } else {
            None
        };

        // Draft privacy rule: only return drafts authored by the viewer's own side.
        let mut m_stmt = conn.prepare(
            "SELECT m.id, m.seq, u.username, m.side, m.state, m.hold_reason, m.source, m.body, m.created_at, m.sent_at
             FROM messages m JOIN users u ON u.id = m.author_user_id
             WHERE m.parley_id = ?1 AND (m.state = 'sent' OR m.side = ?2)
             ORDER BY m.seq ASC",
        )?;
        let messages: Vec<MessageView> = m_stmt
            .query_map(params![id, viewer_side.as_str()], |r| {
                Ok(MessageView {
                    id: r.get(0)?,
                    seq: r.get(1)?,
                    author: r.get(2)?,
                    side: Side::parse(&r.get::<_, String>(3)?).unwrap_or(Side::Requester),
                    state: MessageState::parse(&r.get::<_, String>(4)?)
                        .unwrap_or(MessageState::Sent),
                    hold_reason: r
                        .get::<_, Option<String>>(5)?
                        .and_then(|s| HoldReason::parse(&s)),
                    source: r.get(6)?,
                    body: r.get(7)?,
                    created_at: parse_dt(&r.get::<_, String>(8)?),
                    sent_at: r.get::<_, Option<String>>(9)?.map(|s| parse_dt(&s)),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let own_draft = messages
            .iter()
            .find(|m| m.state == MessageState::Draft && m.side == viewer_side);
        let has_own_draft = own_draft.is_some();
        let draft_hold_reason = own_draft.and_then(|d| d.hold_reason);

        let column = match viewer_side {
            Side::Target => project_received_column(phase, turn_owner, has_own_draft)
                .map(|c| c.as_str())
                .unwrap_or("inbox"),
            Side::Requester => project_sent_column(phase, turn_owner, has_own_draft).as_str(),
        };

        let sent_turns = messages
            .iter()
            .filter(|m| m.state == MessageState::Sent)
            .count() as i64;
        let snippet = res_sum
            .clone()
            .or_else(|| messages.last().map(|m| m.body.clone()))
            .unwrap_or_default();

        let resolved_at_dt = res_at.map(|s| parse_dt(&s));
        let resolved_days_left = resolved_at_dt.map(|dt| {
            let elapsed = (Utc::now() - dt).num_days();
            (RESOLVED_RETENTION_DAYS - elapsed).clamp(0, RESOLVED_RETENTION_DAYS)
        });

        drop(m_stmt);
        drop(conn);
        let eff = self.effective_autonomy(&target_tid, &req_uid)?;

        let summary = ParleySummary {
            id,
            direction: if viewer_side == Side::Target {
                "received".to_string()
            } else {
                "sent".to_string()
            },
            column: column.to_string(),
            peer: if viewer_side == Side::Target {
                req_uname
            } else {
                target_uname.clone()
            },
            owner: target_uname.clone(),
            project: proj_slug.clone(),
            thread: thread_slug.clone(),
            thread_address: format!("{target_uname}/{proj_slug}/{thread_slug}"),
            thread_availability: compute_availability(paused, last_seen_s.map(|s| parse_dt(&s))),
            requester_thread,
            subject,
            snippet,
            phase,
            turn_owner,
            sent_turns,
            auto_turns_used: auto_turns,
            max_turns,
            autonomy_mode: eff.mode,
            has_own_draft,
            draft_hold_reason,
            resolution_summary: res_sum,
            resolved_at: resolved_at_dt,
            resolved_days_left,
            updated_at: parse_dt(&updated_s),
        };

        Ok(Some(ParleyDetail {
            summary,
            messages,
            peer_ping_channels: Vec::new(),
        }))
    }

    pub fn list_parleys(
        &self,
        viewer_id: &str,
        direction: &str,
        column_filter: Option<&str>,
        peer_filter: Option<&str>,
        project_filter: Option<&str>,
        thread_filter: Option<&str>,
        query: Option<&str>,
    ) -> Result<Vec<ParleySummary>> {
        let ids: Vec<String> = {
            let conn = self.lock();
            let mut stmt = conn.prepare(
                "SELECT pr.id FROM parleys pr
                 JOIN threads t ON t.id = pr.target_thread_id
                 JOIN projects p ON p.id = t.project_id
                 WHERE (pr.requester_user_id = ?1 OR p.owner_id = ?1)
                 ORDER BY pr.updated_at DESC",
            )?;

            stmt.query_map(params![viewer_id], |r| r.get(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };

        let q_low = query.map(|s| s.to_ascii_lowercase());
        let mut out = Vec::new();
        for id in ids {
            if let Some(detail) = self.get_parley_detail(viewer_id, &id)? {
                let s = detail.summary;
                if direction == "received" && s.direction != "received" {
                    continue;
                }
                if direction == "sent" && s.direction != "sent" {
                    continue;
                }
                if direction == "resolved" && s.phase != ParleyPhase::Resolved {
                    continue;
                }
                if let Some(cf) = column_filter
                    && s.column != cf
                {
                    continue;
                }
                if let Some(pf) = peer_filter
                    && s.peer != pf
                {
                    continue;
                }
                if let Some(pj) = project_filter
                    && s.project != pj
                {
                    continue;
                }
                if let Some(tf) = thread_filter {
                    let pt = format!("{}/{}", s.project, s.thread);
                    if s.thread != tf && pt != tf {
                        continue;
                    }
                }
                if let Some(ref q) = q_low {
                    let hay = format!(
                        "{} {} {} {}",
                        s.subject, s.snippet, s.peer, s.thread_address
                    )
                    .to_ascii_lowercase();
                    if !hay.contains(q) {
                        continue;
                    }
                }
                out.push(s);
            }
        }
        Ok(out)
    }

    pub fn get_me_counts(&self, viewer_id: &str) -> Result<MeCounts> {
        let all = self.list_parleys(viewer_id, "all", None, None, None, None, None)?;
        let mut counts = MeCounts {
            inbox: 0,
            needs_approval: 0,
            needs_follow_up: 0,
            resolved: 0,
        };
        for p in all {
            if p.phase == ParleyPhase::Resolved {
                counts.resolved += 1;
            } else if p.direction == "received" {
                match p.column.as_str() {
                    "inbox" => counts.inbox += 1,
                    "needs_approval" => counts.needs_approval += 1,
                    _ => {}
                }
            } else if p.column == "needs_follow_up" {
                counts.needs_follow_up += 1;
            }
        }
        Ok(counts)
    }

    pub fn get_parley_access_context(
        &self,
        viewer_id: &str,
        parley_id: &str,
    ) -> Result<Option<(Side, String)>> {
        let conn = self.lock();
        let row: Option<(String, String, String, String)> = conn
            .query_row(
                "SELECT pr.requester_user_id, p.owner_id, pr.target_thread_id, pr.phase
                 FROM parleys pr
                 JOIN threads t ON t.id = pr.target_thread_id
                 JOIN projects p ON p.id = t.project_id
                 WHERE pr.id = ?1",
                params![parley_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((req_uid, owner_id, target_tid, phase_s)) = row else {
            return Ok(None);
        };
        let viewer_side = if viewer_id == owner_id {
            Side::Target
        } else if viewer_id == req_uid {
            Side::Requester
        } else {
            return Ok(None);
        };
        if viewer_side == Side::Target && phase_s == "draft_opening" {
            return Ok(None);
        }
        Ok(Some((viewer_side, target_tid)))
    }

    pub fn claim_parley(&self, actor_id: &str, parley_id: &str) -> Result<ClaimOutcome> {
        let conn = self.lock();
        let row: Option<(String, String, String, String, bool, bool)> = conn
            .query_row(
                "SELECT pr.requester_user_id, pr.target_thread_id, p.owner_id, pr.phase,
                        (t.deleted_at IS NOT NULL), (p.deleted_at IS NOT NULL)
                 FROM parleys pr
                 JOIN threads t ON t.id = pr.target_thread_id
                 JOIN projects p ON p.id = t.project_id
                 WHERE pr.id = ?1",
                params![parley_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get::<_, i32>(4)? != 0,
                        r.get::<_, i32>(5)? != 0,
                    ))
                },
            )
            .optional()?;
        let Some((
            requester_user_id,
            target_thread_id,
            owner_id,
            phase_s,
            thread_deleted,
            project_deleted,
        )) = row
        else {
            return Ok(ClaimOutcome::NotFound);
        };
        if actor_id != owner_id {
            if actor_id == requester_user_id {
                return Ok(ClaimOutcome::Forbidden);
            }
            return Ok(ClaimOutcome::NotFound);
        }
        if phase_s == "draft_opening" && actor_id != requester_user_id {
            return Ok(ClaimOutcome::NotFound);
        }
        if thread_deleted || project_deleted {
            return Ok(ClaimOutcome::NotInInbox);
        }
        let n = conn.execute(
            "UPDATE parleys SET phase = 'working', updated_at = ?1
             WHERE id = ?2
               AND phase = 'open'
               AND turn_owner = 'target'
               AND NOT EXISTS (
                   SELECT 1 FROM messages m
                   WHERE m.parley_id = parleys.id
                     AND m.side = 'target'
                     AND m.state = 'draft'
               )",
            params![fmt_dt(Utc::now()), parley_id],
        )?;
        if n > 0 {
            Ok(ClaimOutcome::Claimed {
                requester_user_id,
                target_thread_id,
            })
        } else {
            Ok(ClaimOutcome::NotInInbox)
        }
    }

    pub fn get_parley_webhook_meta(
        &self,
        parley_id: &str,
        recipient_user_id: &str,
    ) -> Result<Option<ParleyWebhookMeta>> {
        let conn = self.lock();
        let row: Option<(String, String, String, String, String, String)> = conn
            .query_row(
                "SELECT ru.id, ru.username, tu.id, tu.username, p.slug, t.slug
                 FROM parleys pr
                 JOIN users ru ON ru.id = pr.requester_user_id
                 JOIN threads t ON t.id = pr.target_thread_id
                 JOIN projects p ON p.id = t.project_id
                 JOIN users tu ON tu.id = p.owner_id
                 WHERE pr.id = ?1",
                params![parley_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()?;

        let Some((req_uid, req_uname, target_uid, target_uname, project, thread)) = row else {
            return Ok(None);
        };

        let (recipient_is_target, peer) = if recipient_user_id == target_uid {
            (true, req_uname)
        } else if recipient_user_id == req_uid {
            (false, target_uname.clone())
        } else {
            return Ok(None);
        };

        let thread_address = format!("{target_uname}/{project}/{thread}");
        Ok(Some(ParleyWebhookMeta {
            parley_id: parley_id.to_string(),
            peer,
            owner: target_uname,
            project,
            thread,
            thread_address,
            recipient_is_target,
        }))
    }

    #[allow(clippy::type_complexity)]
    pub fn post_message(
        &self,
        actor_id: &str,
        parley_id: &str,
        body: &str,
        draft_only: bool,
        source: &str,
    ) -> Result<(
        MessageView,
        Option<HoldReason>,
        String,
        Option<(String, WatchDispatchEvent)>,
    )> {
        let (req_uid, req_tid, target_uid, target_tid, subject, phase_s, auto_turns): (
            String,
            Option<String>,
            String,
            String,
            String,
            String,
            i64,
        ) = {
            let conn = self.lock();
            conn.query_row(
                "SELECT pr.requester_user_id, pr.requester_thread_id, p.owner_id, pr.target_thread_id, pr.subject, pr.phase, pr.auto_turns_used
                 FROM parleys pr
                 JOIN threads t ON t.id = pr.target_thread_id
                 JOIN projects p ON p.id = t.project_id
                 WHERE pr.id = ?1",
                params![parley_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )?
        };

        if phase_s == "resolved" {
            anyhow::bail!("Parley is resolved; reopen it before posting");
        }

        let side = if actor_id == target_uid {
            Side::Target
        } else if actor_id == req_uid {
            if !self.has_thread_access(req_uid.as_str(), &target_tid)? {
                anyhow::bail!("FORBIDDEN_REVOKED");
            }
            Side::Requester
        } else {
            anyhow::bail!("FORBIDDEN");
        };

        let eff = self.effective_autonomy(&target_tid, &req_uid)?;
        let is_human_web = source == "web" && !draft_only;
        let hold_reason = if draft_only {
            Some(HoldReason::DraftRequested)
        } else if is_human_web {
            None
        } else if side == Side::Target {
            if eff.mode == AutonomyMode::Approve {
                Some(HoldReason::ApprovalRequired)
            } else if eff.max_turns > 0 && auto_turns >= eff.max_turns {
                Some(HoldReason::TurnCapReached)
            } else {
                None
            }
        } else {
            None
        };

        let mut conn = self.lock();
        let tx = conn.transaction()?;

        // Replace any existing pending draft on this side if posting a new draft
        if hold_reason.is_some() {
            tx.execute(
                "DELETE FROM messages WHERE parley_id = ?1 AND side = ?2 AND state = 'draft'",
                params![parley_id, side.as_str()],
            )?;
        }

        let next_seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE parley_id = ?1",
            params![parley_id],
            |r| r.get(0),
        )?;
        let author_username: String = tx.query_row(
            "SELECT username FROM users WHERE id = ?1",
            params![actor_id],
            |r| r.get(0),
        )?;

        let msg_id = format!("msg_{}", Uuid::new_v4().simple());
        let now = Utc::now();
        let now_s = fmt_dt(now);
        let state = if hold_reason.is_some() {
            MessageState::Draft
        } else {
            MessageState::Sent
        };
        let sent_at = (state == MessageState::Sent).then_some(now);

        tx.execute(
            "INSERT INTO messages (id, parley_id, seq, author_user_id, side, state, hold_reason, source, body, created_at, sent_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                msg_id,
                parley_id,
                next_seq,
                actor_id,
                side.as_str(),
                state.as_str(),
                hold_reason.map(|h| h.as_str()),
                source,
                body,
                now_s,
                sent_at.map(fmt_dt),
            ],
        )?;

        let other_user_id = if side == Side::Target {
            req_uid.clone()
        } else {
            target_uid.clone()
        };

        let mut dispatch: Option<(String, WatchDispatchEvent)> = None;
        if state == MessageState::Sent {
            let new_auto_turns = if side == Side::Target {
                if is_human_web { 0 } else { auto_turns + 1 }
            } else {
                auto_turns
            };
            tx.execute(
                "UPDATE parleys SET phase = 'open', turn_owner = ?1, auto_turns_used = ?2, max_turns = ?3, updated_at = ?4 WHERE id = ?5",
                params![side.opposite().as_str(), new_auto_turns, eff.max_turns, now_s, parley_id],
            )?;

            // Emit watch dispatch event for the recipient's bound thread (target_thread or requester_thread)
            let notify_thread_id = if side == Side::Requester {
                Some(target_tid.clone())
            } else {
                req_tid.clone()
            };
            if let Some(ntid) = notify_thread_id
                && other_user_id != actor_id
            {
                let info: Option<(String, String, String)> = tx
                        .query_row(
                            "SELECT u.username, p.slug, t.slug FROM threads t
                             JOIN projects p ON p.id = t.project_id JOIN users u ON u.id = p.owner_id
                             WHERE t.id = ?1 AND t.deleted_at IS NULL",
                            params![ntid],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                        )
                        .optional()?;
                if let Some((u_name, p_slug, t_slug)) = info {
                    let addr = format!("{u_name}/{p_slug}/{t_slug}");
                    tx.execute(
                            "INSERT INTO watch_events (user_id, parley_id, msg_seq, thread_address, project_slug, thread_slug, sender_username, subject, body, turn_count, max_turns, created_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                            params![other_user_id, parley_id, next_seq, addr, p_slug, t_slug, author_username, subject, body, new_auto_turns, eff.max_turns, now_s],
                        )?;
                    let event_id = tx.last_insert_rowid();
                    dispatch = Some((
                        other_user_id.clone(),
                        WatchDispatchEvent {
                            event_id,
                            parley_id: parley_id.to_string(),
                            msg_seq: next_seq,
                            thread_address: addr,
                            project: p_slug,
                            thread: t_slug,
                            sender: author_username.clone(),
                            subject,
                            body: body.to_string(),
                            turn_count: new_auto_turns,
                            max_turns: eff.max_turns,
                        },
                    ));
                }
            }
        } else {
            tx.execute(
                "UPDATE parleys SET updated_at = ?1 WHERE id = ?2",
                params![now_s, parley_id],
            )?;
        }

        tx.commit()?;
        Ok((
            MessageView {
                id: msg_id,
                seq: next_seq,
                author: author_username,
                side,
                state,
                hold_reason,
                source: source.to_string(),
                body: body.to_string(),
                created_at: now,
                sent_at,
            },
            hold_reason,
            other_user_id,
            dispatch,
        ))
    }

    pub fn edit_draft(
        &self,
        actor_id: &str,
        parley_id: &str,
        msg_id: &str,
        new_body: &str,
    ) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "UPDATE messages SET body = ?1 WHERE id = ?2 AND parley_id = ?3 AND author_user_id = ?4 AND state = 'draft'",
            params![new_body, msg_id, parley_id, actor_id],
        )?;
        Ok(n > 0)
    }

    pub fn discard_draft(&self, actor_id: &str, parley_id: &str, msg_id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "DELETE FROM messages WHERE id = ?1 AND parley_id = ?2 AND author_user_id = ?3 AND state = 'draft'",
            params![msg_id, parley_id, actor_id],
        )?;
        Ok(n > 0)
    }

    #[allow(clippy::type_complexity)]
    pub fn approve_draft(
        &self,
        actor_id: &str,
        parley_id: &str,
        msg_id: &str,
        edited_body: Option<&str>,
    ) -> Result<Option<(i64, String, Option<(String, WatchDispatchEvent)>)>> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let row: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT seq, side, body FROM messages
                 WHERE id = ?1 AND parley_id = ?2 AND author_user_id = ?3 AND state = 'draft'",
                params![msg_id, parley_id, actor_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((seq, side_s, cur_body)) = row else {
            return Ok(None);
        };
        let side = Side::parse(&side_s).unwrap_or(Side::Target);
        let final_body = edited_body.unwrap_or(&cur_body);
        let now_s = fmt_dt(Utc::now());

        let (req_uid, req_tid, target_uid, target_tid, subject, auto_turns_used, max_turns): (
            String,
            Option<String>,
            String,
            String,
            String,
            i64,
            i64,
        ) = tx.query_row(
            "SELECT pr.requester_user_id, pr.requester_thread_id, p.owner_id, pr.target_thread_id, pr.subject, pr.auto_turns_used, pr.max_turns
             FROM parleys pr JOIN threads t ON t.id = pr.target_thread_id JOIN projects p ON p.id = t.project_id
             WHERE pr.id = ?1",
            params![parley_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )?;
        let new_auto_turns = if side == Side::Target {
            0
        } else {
            auto_turns_used
        };

        tx.execute(
            "UPDATE messages SET body = ?1, state = 'sent', hold_reason = NULL, sent_at = ?2 WHERE id = ?3",
            params![final_body, now_s, msg_id],
        )?;
        tx.execute(
            "UPDATE parleys SET phase = 'open', turn_owner = ?1, auto_turns_used = ?2, updated_at = ?3 WHERE id = ?4",
            params![side.opposite().as_str(), new_auto_turns, now_s, parley_id],
        )?;
        let author_username: String = tx.query_row(
            "SELECT username FROM users WHERE id = ?1",
            params![actor_id],
            |r| r.get(0),
        )?;

        let other_user_id = if side == Side::Target {
            req_uid
        } else {
            target_uid
        };
        let notify_tid = if side == Side::Requester {
            Some(target_tid)
        } else {
            req_tid
        };

        let mut dispatch = None;
        if let Some(ntid) = notify_tid
            && other_user_id != actor_id
        {
            let info: Option<(String, String, String)> = tx
                .query_row(
                    "SELECT u.username, p.slug, t.slug FROM threads t
                         JOIN projects p ON p.id = t.project_id JOIN users u ON u.id = p.owner_id
                         WHERE t.id = ?1 AND t.deleted_at IS NULL",
                    params![ntid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if let Some((u_name, p_slug, t_slug)) = info {
                let addr = format!("{u_name}/{p_slug}/{t_slug}");
                tx.execute(
                    "INSERT INTO watch_events (user_id, parley_id, msg_seq, thread_address, project_slug, thread_slug, sender_username, subject, body, turn_count, max_turns, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        other_user_id,
                        parley_id,
                        seq,
                        addr,
                        p_slug,
                        t_slug,
                        author_username,
                        subject,
                        final_body,
                        new_auto_turns,
                        max_turns,
                        now_s
                    ],
                )?;
                let event_id = tx.last_insert_rowid();
                dispatch = Some((
                    other_user_id.clone(),
                    WatchDispatchEvent {
                        event_id,
                        parley_id: parley_id.to_string(),
                        msg_seq: seq,
                        thread_address: addr,
                        project: p_slug,
                        thread: t_slug,
                        sender: author_username,
                        subject,
                        body: final_body.to_string(),
                        turn_count: new_auto_turns,
                        max_turns,
                    },
                ));
            }
        }

        tx.commit()?;
        Ok(Some((seq, other_user_id, dispatch)))
    }

    pub fn resolve_parley(
        &self,
        actor_id: &str,
        parley_id: &str,
        summary: &str,
    ) -> Result<Option<String>> {
        let conn = self.lock();
        let info: Option<(String, String)> = conn
            .query_row(
                "SELECT pr.requester_user_id, p.owner_id
                 FROM parleys pr JOIN threads t ON t.id = pr.target_thread_id JOIN projects p ON p.id = t.project_id
                 WHERE pr.id = ?1",
                params![parley_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((req_uid, target_uid)) = info else {
            return Ok(None);
        };
        if actor_id != req_uid && actor_id != target_uid {
            return Ok(None);
        }
        let now_s = fmt_dt(Utc::now());
        conn.execute(
            "UPDATE parleys SET phase = 'resolved', resolution_summary = ?1, resolved_at = ?2, updated_at = ?2 WHERE id = ?3",
            params![summary, now_s, parley_id],
        )?;
        let other = if actor_id == req_uid {
            target_uid
        } else {
            req_uid
        };
        Ok(Some(other))
    }

    pub fn reopen_parley(
        &self,
        actor_id: &str,
        parley_id: &str,
    ) -> Result<Result<String, &'static str>> {
        let (req_uid, target_uid, target_tid, deleted): (String, String, String, bool) = {
            let conn = self.lock();
            let row = conn
                .query_row(
                    "SELECT pr.requester_user_id, p.owner_id, pr.target_thread_id, (t.deleted_at IS NOT NULL)
                     FROM parleys pr JOIN threads t ON t.id = pr.target_thread_id JOIN projects p ON p.id = t.project_id
                     WHERE pr.id = ?1",
                    params![parley_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i32>(3)? != 0)),
                )
                .optional()?;
            let Some(r) = row else {
                return Ok(Err("not_found"));
            };
            r
        };
        if actor_id != req_uid && actor_id != target_uid {
            return Ok(Err("forbidden"));
        }
        if deleted {
            return Ok(Err("thread_deleted"));
        }
        if !self.has_thread_access(&req_uid, &target_tid)? {
            return Ok(Err("access_revoked"));
        }
        let conn = self.lock();
        conn.execute(
            "UPDATE parleys SET phase = 'open', resolved_at = NULL, updated_at = ?1 WHERE id = ?2",
            params![fmt_dt(Utc::now()), parley_id],
        )?;
        let other = if actor_id == req_uid {
            target_uid
        } else {
            req_uid
        };
        Ok(Ok(other))
    }

    pub fn replay_watch_events(
        &self,
        user_id: &str,
        after_event_id: i64,
    ) -> Result<Vec<WatchDispatchEvent>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT event_id, parley_id, msg_seq, thread_address, project_slug, thread_slug, sender_username, subject, body, turn_count, max_turns
             FROM watch_events WHERE user_id = ?1 AND event_id > ?2 ORDER BY event_id ASC LIMIT 200",
        )?;
        let rows = stmt
            .query_map(params![user_id, after_event_id], |r| {
                Ok(WatchDispatchEvent {
                    event_id: r.get(0)?,
                    parley_id: r.get(1)?,
                    msg_seq: r.get(2)?,
                    thread_address: r.get(3)?,
                    project: r.get(4)?,
                    thread: r.get(5)?,
                    sender: r.get(6)?,
                    subject: r.get(7)?,
                    body: r.get(8)?,
                    turn_count: r.get(9)?,
                    max_turns: r.get(10)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_webhooks(&self, user_id: &str) -> Result<Vec<WebhookView>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, url, events_json, last_status, last_error FROM webhooks WHERE user_id = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                let events_raw: String = r.get(3)?;
                let events: Vec<String> = serde_json::from_str(&events_raw).unwrap_or_default();
                Ok(WebhookView {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    url: r.get(2)?,
                    events,
                    last_status: r.get(4)?,
                    last_error: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_webhook(
        &self,
        user_id: &str,
        name: &str,
        url: &str,
        events: &[String],
    ) -> Result<WebhookView> {
        let conn = self.lock();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM webhooks WHERE user_id = ?1",
            params![user_id],
            |r| r.get(0),
        )?;
        if count >= parley_core::MAX_WEBHOOKS_PER_USER {
            anyhow::bail!(
                "Maximum webhooks per user ({}) reached",
                parley_core::MAX_WEBHOOKS_PER_USER
            );
        }
        let id = format!("wh_{}", Uuid::new_v4().simple());
        let events_json = serde_json::to_string(events)?;
        conn.execute(
            "INSERT INTO webhooks (id, user_id, name, url, events_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, user_id, name, url, events_json, fmt_dt(Utc::now())],
        )?;
        Ok(WebhookView {
            id,
            name: name.to_string(),
            url: url.to_string(),
            events: events.to_vec(),
            last_status: None,
            last_error: None,
        })
    }

    pub fn delete_webhook(&self, user_id: &str, id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "DELETE FROM webhooks WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
        )?;
        Ok(n > 0)
    }

    pub fn update_webhook_status(&self, id: &str, status: Option<&str>, err: Option<&str>) {
        let conn = self.lock();
        let _ = conn.execute(
            "UPDATE webhooks SET last_status = ?1, last_error = ?2 WHERE id = ?3",
            params![status, err, id],
        );
    }

    pub fn save_push_subscription(
        &self,
        user_id: &str,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
    ) -> Result<String> {
        let conn = self.lock();
        let id = format!("psh_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO push_subscriptions (id, user_id, endpoint, p256dh, auth, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(endpoint) DO UPDATE SET user_id = excluded.user_id, p256dh = excluded.p256dh, auth = excluded.auth",
            params![id, user_id, endpoint, p256dh, auth, fmt_dt(Utc::now())],
        )?;
        Ok(id)
    }

    pub fn delete_push_subscription(&self, user_id: &str, id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute(
            "DELETE FROM push_subscriptions WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
        )?;
        Ok(n > 0)
    }

    pub fn count_active_threads(&self) -> Result<i64> {
        let conn = self.lock();
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM threads WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn write_audit(
        &self,
        actor_id: Option<&str>,
        action: &str,
        target_type: &str,
        target_id: &str,
        detail: serde_json::Value,
    ) {
        let conn = self.lock();
        let _ = conn.execute(
            "INSERT INTO audit_log (id, actor_user_id, action, target_type, target_id, detail_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                format!("aud_{}", Uuid::new_v4().simple()),
                actor_id,
                action,
                target_type,
                target_id,
                detail.to_string(),
                fmt_dt(Utc::now()),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_is_idempotent_on_reopened_database() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("parley.db");

        {
            let db = Db::open(&db_path).unwrap();
            let user = db.create_user("alice", true).unwrap();
            assert_eq!(user.username, "alice");
            db.migrate().unwrap();
        }

        let reopened = Db::open(&db_path).unwrap();
        reopened.migrate().unwrap();
        let found = reopened.get_user_by_username("alice").unwrap();
        assert_eq!(found.map(|u| u.username).as_deref(), Some("alice"));
    }
}
