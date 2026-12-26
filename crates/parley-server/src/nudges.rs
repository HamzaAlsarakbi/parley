//! Operator-provisioned nudge destinations keyed by immutable user ID,
//! isolated strictly from user `PARLEY_WEBHOOK_ALLOWLIST`.
//! No address, trigger credential, or provider response leaks to senders.

use crate::auth::{AppState, OperatorUser};
use crate::config::Config;
use crate::db::Db;
use crate::error::{ApiError, ApiResult};
use crate::ssrf::{
    WebhookNotification, is_discord_webhook_url, is_telegram_webhook_url, resolve_and_validate,
    validate_webhook_url,
};
use anyhow::{Result, bail, ensure};
use axum::Json;
use axum::extract::{Path, State};
use parley_core::PingChannel;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

const OPERATOR_CHANNELS: &[PingChannel] = &[
    PingChannel::Email,
    PingChannel::Dot,
    PingChannel::Grokbot,
    PingChannel::Claude,
    PingChannel::Muse,
];

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NudgeDestination {
    pub email: Option<String>,
    pub dot: Option<String>,
    pub grokbot: Option<NudgeHook>,
    pub claude: Option<NudgeHook>,
    pub muse: Option<NudgeHook>,
}

impl fmt::Debug for NudgeDestination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NudgeDestination")
            .field("email_set", &self.email.is_some())
            .field("dot_set", &self.dot.is_some())
            .field("grokbot_set", &self.grokbot.is_some())
            .field("claude_set", &self.claude.is_some())
            .field("muse_set", &self.muse.is_some())
            .finish()
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NudgeHook {
    pub url: String,
    pub token: String,
}

impl fmt::Debug for NudgeHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NudgeHook")
            .field("url", &self.url)
            .field("token", &"<redacted>")
            .finish()
    }
}

/// Validates a plain email address, rejecting CR/LF, controls, whitespace, and malformed domains.
pub fn validate_email(raw: &str) -> Result<String> {
    if raw.chars().any(|c| c.is_control()) {
        bail!("Email address contains control characters");
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 254 {
        bail!("Email address must be 1 to 254 characters");
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '<' | '>' | ',' | ';' | '"' | '\\'))
    {
        bail!("Email address contains disallowed characters");
    }
    let mut parts = trimmed.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some() || local.is_empty() || local.len() > 64 || domain.is_empty() {
        bail!("Invalid email address format");
    }
    if !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
        || !domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        bail!("Invalid email domain");
    }
    Ok(trimmed.to_string())
}

/// Validates a hostname for the outbound nudge allowlist (no scheme, path, IP literal, or localhost).
pub fn validate_allowlist_host(raw: &str) -> Result<String> {
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("Allowlist host must not contain whitespace or control characters");
    }
    let host = raw.trim().to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 {
        bail!("Allowlist host must be 1 to 253 characters");
    }
    if host.contains('/')
        || host.contains(':')
        || host.contains('@')
        || host.starts_with('.')
        || host.ends_with('.')
    {
        bail!("Allowlist entry must be a bare hostname");
    }
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.parse::<IpAddr>().is_ok()
        || host.starts_with('[')
    {
        bail!("Allowlist host cannot be localhost or an IP literal");
    }
    if !host.contains('.')
        || host.contains("..")
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
    {
        bail!("Invalid allowlist hostname");
    }
    Ok(host)
}

/// Parses and validates `PARLEY_NUDGE_DESTINATIONS` JSON at startup without logging raw secrets.
pub fn parse_nudge_destinations_json(raw: &str) -> Result<HashMap<String, NudgeDestination>> {
    let parsed: HashMap<String, NudgeDestination> =
        serde_json::from_str(raw).map_err(|_| anyhow::anyhow!("Invalid JSON map"))?;
    let mut out = HashMap::with_capacity(parsed.len());
    for (uid, mut dest) in parsed {
        if let Some(ref e) = dest.email {
            dest.email = Some(validate_email(e)?);
        }
        if let Some(ref d) = dest.dot {
            dest.dot = Some(validate_email(d)?);
        }
        out.insert(uid, dest);
    }
    Ok(out)
}

/// Effective outbound nudge allowlist: union of `PARLEY_NUDGE_ALLOWLIST` env baseline and DB rows.
/// Never reads `PARLEY_WEBHOOK_ALLOWLIST`.
pub fn effective_nudge_allowlist(db: &Db, config: &Config) -> ApiResult<Vec<String>> {
    let mut hosts: Vec<String> = config.nudge_allowlist.clone();
    let c = db.lock();
    let mut stmt = c.prepare("SELECT host FROM nudge_allowlist ORDER BY host")?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for h in rows {
        if !hosts.contains(&h) {
            hosts.push(h);
        }
    }
    Ok(hosts)
}

fn channel_privilege_override(db: &Db, uid: &str, channel: PingChannel) -> ApiResult<Option<bool>> {
    let c = db.lock();
    let val: Option<i64> = c
        .query_row(
            "SELECT enabled FROM user_nudge_privileges WHERE user_id = ?1 AND channel = ?2",
            params![uid, channel.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(val.map(|v| v != 0))
}

fn db_destination_for(
    db: &Db,
    uid: &str,
    channel: PingChannel,
) -> ApiResult<Option<(String, String)>> {
    let c = db.lock();
    Ok(c.query_row(
        "SELECT target, token FROM user_nudge_destinations WHERE user_id = ?1 AND channel = ?2",
        params![uid, channel.as_str()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?)
}

/// Resolves the effective destination for `(uid, channel)` combining DB overrides and env baseline.
/// Returns `Ok(None)` when unconfigured or explicitly revoked via operator privileges.
fn resolve_destination(
    db: &Db,
    config: &Config,
    uid: &str,
    channel: PingChannel,
) -> ApiResult<Option<NudgeDestination>> {
    if !channel.is_operator_nudge() {
        return Ok(None);
    }
    // If operator explicitly revoked this channel privilege, block delivery even if env has it.
    if channel_privilege_override(db, uid, channel)? == Some(false) {
        return Ok(None);
    }
    if let Some((target, token)) = db_destination_for(db, uid, channel)? {
        let mut dest = NudgeDestination::default();
        match channel {
            PingChannel::Email => dest.email = Some(target),
            PingChannel::Dot => dest.dot = Some(target),
            PingChannel::Grokbot => dest.grokbot = Some(NudgeHook { url: target, token }),
            PingChannel::Claude => dest.claude = Some(NudgeHook { url: target, token }),
            PingChannel::Muse => dest.muse = Some(NudgeHook { url: target, token }),
            _ => return Ok(None),
        }
        return Ok(Some(dest));
    }
    Ok(config.nudge_destinations.get(uid).cloned())
}

/// Returns the list of ping channel names configured and enabled for `peer_uid`.
/// Exposes channel slugs only — never addresses, URLs, or credentials.
pub fn configured_ping_channels(
    db: &Db,
    config: &Config,
    peer_uid: &str,
) -> ApiResult<Vec<String>> {
    let mut out = Vec::new();
    let hooks = db.list_webhooks(peer_uid)?;
    let has_discord = hooks.iter().any(|h| {
        is_discord_webhook_url(&h.url)
            && (h.events.is_empty() || h.events.iter().any(|e| e == "ping"))
    });
    if has_discord {
        out.push("discord".to_string());
    }
    let has_telegram = hooks.iter().any(|h| {
        is_telegram_webhook_url(&h.url)
            && (h.events.is_empty() || h.events.iter().any(|e| e == "ping"))
    });
    if has_telegram {
        out.push("telegram".to_string());
    }

    let allowed = effective_nudge_allowlist(db, config)?;
    let dummy_note = WebhookNotification::ping(
        &config.public_origin,
        "par_check",
        "peer",
        "proj",
        "thread",
        "owner/proj/thread",
        "check",
    );
    for &ch in OPERATOR_CHANNELS {
        if let Some(dest) = resolve_destination(db, config, peer_uid, ch)?
            && prepare(
                dest,
                ch,
                &dummy_note,
                &allowed,
                config.resend_api_key.as_deref(),
                config.email_from.as_deref(),
            )
            .ok()
            .flatten()
            .is_some()
        {
            out.push(ch.as_str().to_string());
        }
    }
    Ok(out)
}

fn payload(channel: PingChannel, n: &WebhookNotification) -> Value {
    let text = format!("{}\n{}\n{}", n.title, n.summary, n.board_url);
    match channel {
        PingChannel::Claude => json!({ "text": text }),
        _ => json!({
            "event": "parley.ping",
            "channel": channel.as_str(),
            "text": text,
            "url": n.board_url,
        }),
    }
}

pub fn prepare(
    d: NudgeDestination,
    channel: PingChannel,
    n: &WebhookNotification,
    nudge_allowlist: &[String],
    resend_api_key: Option<&str>,
    email_from: Option<&str>,
) -> Result<Option<(url::Url, String, Value)>> {
    let mut body = payload(channel, n);
    let hook = match channel {
        PingChannel::Email | PingChannel::Dot => {
            let dot = channel == PingChannel::Dot;
            let Some(raw_address) = (if dot { d.dot } else { d.email }) else {
                return Ok(None);
            };
            let address = validate_email(&raw_address)?;
            let from_raw =
                email_from.ok_or_else(|| anyhow::anyhow!("PARLEY_EMAIL_FROM not configured"))?;
            let from = validate_email(from_raw)?;
            let resend_key = resend_api_key
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .ok_or_else(|| anyhow::anyhow!("PARLEY_RESEND_KEY not configured"))?;
            let subject = if dot {
                "[Parley Dot] New nudge"
            } else {
                "[Parley] New nudge"
            };
            body = json!({
                "from": from,
                "to": [address],
                "subject": subject,
                "text": body["text"],
            });
            Some(NudgeHook {
                url: "https://api.resend.com/emails".into(),
                token: resend_key.to_string(),
            })
        }
        PingChannel::Grokbot => d.grokbot,
        PingChannel::Claude => d.claude,
        PingChannel::Muse => d.muse,
        _ => None,
    };

    let Some(hook) = hook else {
        return Ok(None);
    };
    ensure!(
        !hook.token.trim().is_empty() && !hook.token.chars().any(|c| c.is_control()),
        "Empty or invalid credential"
    );

    let url = validate_webhook_url(&hook.url, nudge_allowlist)?;
    if channel == PingChannel::Claude {
        let p = url.path();
        ensure!(
            url.host_str() == Some("api.anthropic.com")
                && p.starts_with("/v1/claude_code/routines/")
                && p.ends_with("/fire")
                && p.len() > "/v1/claude_code/routines//fire".len(),
            "Expected Claude routine URL"
        );
    }
    Ok(Some((url, hook.token, body)))
}

pub async fn send(
    db: &Db,
    config: &Config,
    uid: &str,
    channel: PingChannel,
    n: &WebhookNotification,
) -> Result<bool> {
    let Some(dest) = resolve_destination(db, config, uid, channel)
        .map_err(|_| anyhow::anyhow!("Destination lookup failed"))?
    else {
        return Ok(false);
    };
    let allowed = effective_nudge_allowlist(db, config)
        .map_err(|_| anyhow::anyhow!("Allowlist lookup failed"))?;
    let Some((url, token, body)) = prepare(
        dest,
        channel,
        n,
        &allowed,
        config.resend_api_key.as_deref(),
        config.email_from.as_deref(),
    )?
    else {
        return Ok(false);
    };

    let addrs = resolve_and_validate(&url).await?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .resolve_to_addrs(url.host_str().unwrap_or_default(), &addrs)
        .build()?;

    let mut req = client.post(url).bearer_auth(token).json(&body);
    if channel == PingChannel::Claude {
        req = req
            .header("anthropic-beta", "experimental-cc-routine-2026-04-01")
            .header("anthropic-version", "2023-06-01");
    }
    ensure!(req.send().await?.status().is_success(), "Delivery rejected");
    Ok(true)
}

// ==================== OPERATOR NUDGE MANAGEMENT ENDPOINTS ====================

pub async fn operator_get_nudges(
    State(state): State<Arc<AppState>>,
    OperatorUser(_auth): OperatorUser,
) -> ApiResult<Json<Value>> {
    let mut allowlist = Vec::new();
    for host in &state.config.nudge_allowlist {
        allowlist.push(json!({ "host": host, "source": "env" }));
    }
    {
        let c = state.db.lock();
        let mut stmt = c.prepare("SELECT host FROM nudge_allowlist ORDER BY host")?;
        let db_hosts = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for host in db_hosts {
            if !state.config.nudge_allowlist.contains(&host) {
                allowlist.push(json!({ "host": host, "source": "operator" }));
            }
        }
    }

    let users = state.db.list_users()?;
    let mut user_rows = Vec::with_capacity(users.len());
    for u in users {
        let mut allowed_channels = Vec::new();
        let mut destinations = Map::new();
        for &ch in OPERATOR_CHANNELS {
            let db_dest = db_destination_for(&state.db, &u.id, ch)?;
            let env_dest = state.config.nudge_destinations.get(&u.id);
            let priv_override = channel_privilege_override(&state.db, &u.id, ch)?;

            let effective_dest: Option<(String, bool)> = if let Some((target, token)) = db_dest {
                Some((target, !token.trim().is_empty()))
            } else if let Some(ed) = env_dest {
                match ch {
                    PingChannel::Email => ed.email.as_ref().map(|e| (e.clone(), false)),
                    PingChannel::Dot => ed.dot.as_ref().map(|e| (e.clone(), false)),
                    PingChannel::Grokbot => ed
                        .grokbot
                        .as_ref()
                        .map(|h| (h.url.clone(), !h.token.trim().is_empty())),
                    PingChannel::Claude => ed
                        .claude
                        .as_ref()
                        .map(|h| (h.url.clone(), !h.token.trim().is_empty())),
                    PingChannel::Muse => ed
                        .muse
                        .as_ref()
                        .map(|h| (h.url.clone(), !h.token.trim().is_empty())),
                    _ => None,
                }
            } else {
                None
            };

            let is_allowed = match priv_override {
                Some(b) => b,
                None => effective_dest.is_some(),
            };
            if is_allowed {
                allowed_channels.push(ch.as_str());
            }
            if let Some((target, has_token)) = effective_dest {
                let mut entry = Map::new();
                entry.insert("target".into(), json!(target));
                if matches!(
                    ch,
                    PingChannel::Grokbot | PingChannel::Claude | PingChannel::Muse
                ) {
                    entry.insert("has_token".into(), json!(has_token));
                }
                destinations.insert(ch.as_str().to_string(), Value::Object(entry));
            }
        }
        user_rows.push(json!({
            "id": u.id,
            "username": u.username,
            "allowed_channels": allowed_channels,
            "destinations": Value::Object(destinations),
        }));
    }

    Ok(Json(json!({
        "allowlist": allowlist,
        "users": user_rows,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddAllowlistHostReq {
    pub host: String,
}

pub async fn operator_add_nudge_host(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Json(req): Json<AddAllowlistHostReq>,
) -> ApiResult<Json<Value>> {
    let host =
        validate_allowlist_host(&req.host).map_err(|e| ApiError::bad_request(e.to_string()))?;
    if state.config.nudge_allowlist.contains(&host) {
        return Err(ApiError::Conflict(
            "host_exists",
            format!("{host} is already in the env baseline allowlist"),
        ));
    }
    let inserted = state.db.lock().execute(
        "INSERT OR IGNORE INTO nudge_allowlist(host, created_by, created_at) VALUES(?1, ?2, ?3)",
        params![host, auth.user.id, chrono::Utc::now().to_rfc3339()],
    )?;
    if inserted == 0 {
        return Err(ApiError::Conflict(
            "host_exists",
            format!("{host} is already in the nudge allowlist"),
        ));
    }
    state.db.write_audit(
        Some(&auth.user.id),
        "operator.nudge_allowlist_added",
        "nudge_allowlist",
        &host,
        json!({ "host": host }),
    );
    Ok(Json(json!({ "ok": true, "host": host })))
}

pub async fn operator_remove_nudge_host(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Path(raw_host): Path<String>,
) -> ApiResult<Json<Value>> {
    let host = raw_host.trim().to_ascii_lowercase();
    if state.config.nudge_allowlist.contains(&host) {
        return Err(ApiError::bad_request(
            "Cannot remove an env baseline host from the dashboard",
        ));
    }
    let deleted = state
        .db
        .lock()
        .execute("DELETE FROM nudge_allowlist WHERE host = ?1", [&host])?;
    if deleted == 0 {
        return Err(ApiError::NotFound(
            "Host not found in nudge allowlist".into(),
        ));
    }
    state.db.write_audit(
        Some(&auth.user.id),
        "operator.nudge_allowlist_removed",
        "nudge_allowlist",
        &host,
        json!({ "host": host }),
    );
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPrivilegeReq {
    pub channel: String,
    pub enabled: bool,
}

pub async fn operator_set_user_privilege(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Path(username): Path<String>,
    Json(req): Json<SetPrivilegeReq>,
) -> ApiResult<Json<Value>> {
    let channel = PingChannel::parse_operator_nudge(&req.channel)
        .ok_or_else(|| ApiError::bad_request("Unknown operator nudge channel"))?;
    let target = state
        .db
        .get_user_by_username(&username)?
        .ok_or_else(|| ApiError::NotFound("User not found".into()))?;
    state.db.lock().execute(
        "INSERT INTO user_nudge_privileges(user_id, channel, enabled) VALUES(?1, ?2, ?3)
         ON CONFLICT(user_id, channel) DO UPDATE SET enabled = excluded.enabled",
        params![target.id, channel.as_str(), i64::from(req.enabled)],
    )?;
    state.db.write_audit(
        Some(&auth.user.id),
        "operator.nudge_privilege_updated",
        "user",
        &target.id,
        json!({ "channel": channel.as_str(), "enabled": req.enabled }),
    );
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetDestinationReq {
    pub channel: String,
    pub target: String,
    #[serde(default)]
    pub token: Option<String>,
}

pub async fn operator_set_user_destination(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Path(username): Path<String>,
    Json(req): Json<SetDestinationReq>,
) -> ApiResult<Json<Value>> {
    let channel = PingChannel::parse_operator_nudge(&req.channel)
        .ok_or_else(|| ApiError::bad_request("Unknown operator nudge channel"))?;
    let target_user = state
        .db
        .get_user_by_username(&username)?
        .ok_or_else(|| ApiError::NotFound("User not found".into()))?;

    let trimmed_target = req.target.trim();
    if trimmed_target.is_empty() {
        state.db.lock().execute(
            "DELETE FROM user_nudge_destinations WHERE user_id = ?1 AND channel = ?2",
            params![target_user.id, channel.as_str()],
        )?;
        state.db.write_audit(
            Some(&auth.user.id),
            "operator.nudge_destination_cleared",
            "user",
            &target_user.id,
            json!({ "channel": channel.as_str() }),
        );
        return Ok(Json(json!({ "ok": true })));
    }

    let (clean_target, clean_token) = match channel {
        PingChannel::Email | PingChannel::Dot => {
            let email =
                validate_email(trimmed_target).map_err(|e| ApiError::bad_request(e.to_string()))?;
            (email, String::new())
        }
        PingChannel::Grokbot | PingChannel::Claude | PingChannel::Muse => {
            let allowed = effective_nudge_allowlist(&state.db, &state.config)?;
            let url = validate_webhook_url(trimmed_target, &allowed)
                .map_err(|_| ApiError::bad_request("URL must be HTTPS on the nudge allowlist"))?;
            if channel == PingChannel::Claude {
                let p = url.path();
                if url.host_str() != Some("api.anthropic.com")
                    || !p.starts_with("/v1/claude_code/routines/")
                    || !p.ends_with("/fire")
                    || p.len() <= "/v1/claude_code/routines//fire".len()
                {
                    return Err(ApiError::bad_request(
                        "Claude destination must match https://api.anthropic.com/v1/claude_code/routines/.../fire",
                    ));
                }
            }
            let existing_token = db_destination_for(&state.db, &target_user.id, channel)?
                .map(|(_, t)| t)
                .unwrap_or_default();
            let next_token = match req
                .token
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                Some(t) => {
                    if t.chars().any(|c| c.is_control()) {
                        return Err(ApiError::bad_request("Token contains control characters"));
                    }
                    t.to_string()
                }
                None if !existing_token.is_empty() => existing_token,
                None => {
                    return Err(ApiError::bad_request(
                        "Provide a bearer token for this destination",
                    ));
                }
            };
            (url.to_string(), next_token)
        }
        _ => return Err(ApiError::bad_request("Unsupported channel")),
    };

    {
        let mut c = state.db.lock();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO user_nudge_destinations(user_id, channel, target, token, updated_at)
             VALUES(?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(user_id, channel) DO UPDATE
               SET target = excluded.target, token = excluded.token, updated_at = excluded.updated_at",
            params![
                target_user.id,
                channel.as_str(),
                clean_target,
                clean_token,
                chrono::Utc::now().to_rfc3339(),
            ],
        )?;
        tx.execute(
            "INSERT INTO user_nudge_privileges(user_id, channel, enabled) VALUES(?1, ?2, 1)
             ON CONFLICT(user_id, channel) DO UPDATE SET enabled = 1",
            params![target_user.id, channel.as_str()],
        )?;
        tx.commit()?;
    }

    state.db.write_audit(
        Some(&auth.user.id),
        "operator.nudge_destination_updated",
        "user",
        &target_user.id,
        json!({ "channel": channel.as_str() }),
    );
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssrf::is_blocked_ip;
    use std::net::IpAddr;

    #[test]
    fn operator_routes_require_nudge_allowlist_and_send_metadata_only() {
        let note = WebhookNotification::ping(
            "https://example.org",
            "par_test",
            "maya",
            "project",
            "home",
            "noah/project/home",
            "Please check",
        );
        let routes = json!({
            "email": "person@example.org",
            "dot": "task@example.org",
            "grokbot": { "url": "https://hooks.example.org/grok", "token": "g-secret" },
            "muse": { "url": "https://hooks.example.org/muse", "token": "m-secret" },
            "claude": { "url": "https://api.anthropic.com/v1/claude_code/routines/trig_test/fire", "token": "c-secret" }
        });
        for channel in [
            PingChannel::Email,
            PingChannel::Dot,
            PingChannel::Grokbot,
            PingChannel::Muse,
            PingChannel::Claude,
        ] {
            let build = |hosts: &[String]| {
                prepare(
                    serde_json::from_value(routes.clone()).unwrap(),
                    channel,
                    &note,
                    hosts,
                    Some("re_key"),
                    Some("noreply@example.org"),
                )
            };
            // Empty nudge allowlist must reject every channel
            assert!(build(&[]).is_err());

            let (url, _, body) = build(&[
                "api.resend.com".into(),
                "api.anthropic.com".into(),
                "hooks.example.org".into(),
            ])
            .unwrap()
            .unwrap();
            assert_eq!(
                body["text"],
                "Ping from @maya\nPlease check\nhttps://example.org/parleys/par_test"
            );
            assert!(!body.to_string().contains("g-secret"));
            assert!(!body.to_string().contains("re_key"));
            match channel {
                PingChannel::Email => {
                    assert_eq!(url.as_str(), "https://api.resend.com/emails");
                    assert_eq!(body["to"][0], "person@example.org");
                }
                PingChannel::Dot => {
                    assert_eq!(url.as_str(), "https://api.resend.com/emails");
                    assert_eq!(body["to"][0], "task@example.org");
                    assert_eq!(body["subject"], "[Parley Dot] New nudge");
                }
                PingChannel::Claude => assert_eq!(body.as_object().unwrap().len(), 1),
                PingChannel::Grokbot => assert_eq!(url.path(), "/grok"),
                PingChannel::Muse => assert_eq!(url.path(), "/muse"),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn rejects_bad_claude_path_http_empty_token_and_email_crlf() {
        let note = WebhookNotification::ping(
            "https://example.org",
            "par_1",
            "maya",
            "p",
            "t",
            "noah/p/t",
            "hi",
        );
        let allow = vec![
            "api.resend.com".to_string(),
            "api.anthropic.com".to_string(),
            "hooks.example.org".to_string(),
        ];

        // Bad Claude path
        let bad_claude = NudgeDestination {
            claude: Some(NudgeHook {
                url: "https://api.anthropic.com/v1/messages".into(),
                token: "tok".into(),
            }),
            ..Default::default()
        };
        assert!(prepare(bad_claude, PingChannel::Claude, &note, &allow, None, None).is_err());

        // Bad Claude host
        let bad_claude_host = NudgeDestination {
            claude: Some(NudgeHook {
                url: "https://hooks.example.org/v1/claude_code/routines/abc/fire".into(),
                token: "tok".into(),
            }),
            ..Default::default()
        };
        assert!(
            prepare(
                bad_claude_host,
                PingChannel::Claude,
                &note,
                &allow,
                None,
                None
            )
            .is_err()
        );

        // HTTP scheme rejected
        let http_hook = NudgeDestination {
            grokbot: Some(NudgeHook {
                url: "http://hooks.example.org/grok".into(),
                token: "tok".into(),
            }),
            ..Default::default()
        };
        assert!(prepare(http_hook, PingChannel::Grokbot, &note, &allow, None, None).is_err());

        // Empty token rejected
        let empty_tok = NudgeDestination {
            muse: Some(NudgeHook {
                url: "https://hooks.example.org/muse".into(),
                token: "   ".into(),
            }),
            ..Default::default()
        };
        assert!(prepare(empty_tok, PingChannel::Muse, &note, &allow, None, None).is_err());

        // Email CR/LF rejected
        let crlf_email = NudgeDestination {
            email: Some("victim@example.org\r\nBcc: evil@example.org".into()),
            ..Default::default()
        };
        assert!(
            prepare(
                crlf_email,
                PingChannel::Email,
                &note,
                &allow,
                Some("re_key"),
                Some("from@example.org")
            )
            .is_err()
        );
        assert!(
            prepare(
                NudgeDestination {
                    email: Some("ok@example.org".into()),
                    ..Default::default()
                },
                PingChannel::Email,
                &note,
                &allow,
                Some("re_key"),
                Some("from@example.org\nX-Bad: 1")
            )
            .is_err()
        );

        // SSRF blocked IPs sanity (loopback, RFC1918, AWS metadata, IPv6 ULA, IPv4-mapped IPv6)
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.10",
            "169.254.169.254",
            "fc00::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
        ] {
            assert!(is_blocked_ip(ip.parse::<IpAddr>().unwrap()));
        }
    }
}
