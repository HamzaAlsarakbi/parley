use crate::auth::{
    AppState, AuthUser, OperatorUser, PendingChallenge, SessionUser, check_origin_for_public_post,
    extract_cookie,
};
use crate::db::{ClaimOutcome, random_token};
use crate::error::{ApiError, ApiResult};
use crate::events::BusEvent;
use crate::news;
use crate::ssrf::{
    WebhookNotification, is_discord_webhook_url, is_telegram_webhook_url, mask_webhook_url,
    send_metadata_webhook, validate_webhook_url,
};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use chrono::Duration as ChronoDuration;
use futures::Stream;
use parley_core::{
    AutonomyMode, DEFAULT_MAX_TURNS, MeResponse, PingChannel, ShareScope, find_nudge_preset,
    validate_body, validate_description, validate_max_turns, validate_slug, validate_subject,
    validate_summary, validate_title, validate_username,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use webauthn_rs::prelude::*;

const CHALLENGE_COOKIE: &str = "parley_challenge";

fn set_challenge_cookie(state: &AppState, key: &str) -> String {
    if state.config.is_localhost {
        format!("{CHALLENGE_COOKIE}={key}; Path=/; HttpOnly; SameSite=Lax; Max-Age=300")
    } else {
        format!("{CHALLENGE_COOKIE}={key}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=300")
    }
}

fn with_cookie(status: StatusCode, cookie: String, body: Value) -> Response {
    let mut resp = (status, Json(body)).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    resp
}

// ==================== AUTH & PASSKEYS ====================

pub async fn login_begin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    check_origin_for_public_post(&headers, &state)?;
    let ip = state.client_ip(&headers);
    if !state
        .limiter
        .check(&format!("auth:{ip}"), 20, Duration::from_secs(60))
    {
        return Err(ApiError::RateLimited);
    }
    let (mut rcr, state_auth) = state
        .webauthn
        .start_discoverable_authentication()
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("webauthn begin: {e}")))?;
    // Clear conditional mediation so clicking "Sign in with passkey" opens the modal picker.
    rcr.mediation = None;
    let key = random_token("ch_", 24);
    state.store_challenge(key.clone(), PendingChallenge::Login(state_auth));
    Ok(with_cookie(
        StatusCode::OK,
        set_challenge_cookie(&state, &key),
        serde_json::to_value(rcr).unwrap_or_default(),
    ))
}

pub async fn login_finish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(cred): Json<PublicKeyCredential>,
) -> ApiResult<Response> {
    check_origin_for_public_post(&headers, &state)?;
    let key = extract_cookie(&headers, CHALLENGE_COOKIE)
        .ok_or_else(|| ApiError::bad_request("Missing login challenge cookie"))?;
    let Some(PendingChallenge::Login(auth_state)) = state.take_challenge(&key) else {
        return Err(ApiError::bad_request("Login challenge expired"));
    };
    let cred_id_b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(cred.raw_id.as_ref());
    let Some((pk_id, user_id, passkey_json)) = state.db.find_passkey_by_cred_id(&cred_id_b64)?
    else {
        return Err(ApiError::Unauthorized("Unknown passkey".into()));
    };
    let mut passkey: Passkey = serde_json::from_str(&passkey_json)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("passkey decode: {e}")))?;
    let auth_res = state
        .webauthn
        .finish_discoverable_authentication(&cred, auth_state, &[passkey.clone().into()])
        .map_err(|_| ApiError::Unauthorized("Passkey verification failed".into()))?;
    passkey.update_credential(&auth_res);
    let updated_json = serde_json::to_string(&passkey).unwrap_or(passkey_json);
    state.db.update_passkey_after_auth(&pk_id, &updated_json)?;

    let user = state
        .db
        .get_user_by_id(&user_id)?
        .ok_or_else(|| ApiError::Unauthorized("User missing".into()))?;
    let (raw_session, _) = state.db.create_session(&user.id)?;
    Ok(with_cookie(
        StatusCode::OK,
        state.session_set_cookie(&raw_session),
        json!({ "user": user }),
    ))
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
) -> ApiResult<Response> {
    if let Some(raw) = auth.raw_session {
        state.db.delete_session(&raw)?;
    }
    state.events.publish_auth_revoked(&auth.user.id);
    Ok(with_cookie(
        StatusCode::OK,
        state.clear_session_cookie(),
        json!({ "ok": true }),
    ))
}

pub async fn get_invite(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.lookup_invite(&code)? {
        Some((_id, for_name, is_operator, inviter)) => Ok(Json(json!({
            "valid": true,
            "for_name": for_name,
            "operator": is_operator,
            "inviter": inviter
        }))),
        None => Ok(Json(json!({ "valid": false }))),
    }
}

#[derive(Deserialize)]
pub struct InviteBeginReq {
    pub username: String,
}

pub async fn invite_begin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(req): Json<InviteBeginReq>,
) -> ApiResult<Response> {
    check_origin_for_public_post(&headers, &state)?;
    let ip = state.client_ip(&headers);
    if !state
        .limiter
        .check(&format!("inv:{ip}"), 20, Duration::from_secs(60))
    {
        return Err(ApiError::RateLimited);
    }
    let username = req.username.trim().to_ascii_lowercase();
    validate_username(&username)?;
    let Some((invite_id, _for_name, is_operator, _inviter)) = state.db.lookup_invite(&code)? else {
        return Err(ApiError::NotFound("Invite is invalid or expired".into()));
    };
    if state.db.get_user_by_username(&username)?.is_some() {
        return Err(ApiError::Conflict(
            "username_taken",
            format!("Username '{username}' is already taken"),
        ));
    }

    let user_uuid = Uuid::new_v4();
    let (ccr, reg_state) = state
        .webauthn
        .start_passkey_registration(user_uuid, &username, &username, None)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("webauthn reg begin: {e}")))?;
    let key = random_token("ch_", 24);
    state.store_challenge(
        key.clone(),
        PendingChallenge::RegisterInvite {
            invite_id,
            username,
            is_operator,
            reg: reg_state,
        },
    );
    Ok(with_cookie(
        StatusCode::OK,
        set_challenge_cookie(&state, &key),
        serde_json::to_value(ccr).unwrap_or_default(),
    ))
}

pub async fn invite_finish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(_code): Path<String>,
    Json(cred): Json<RegisterPublicKeyCredential>,
) -> ApiResult<Response> {
    check_origin_for_public_post(&headers, &state)?;
    let key = extract_cookie(&headers, CHALLENGE_COOKIE)
        .ok_or_else(|| ApiError::bad_request("Missing registration challenge cookie"))?;
    let Some(PendingChallenge::RegisterInvite {
        invite_id,
        username,
        is_operator,
        reg,
    }) = state.take_challenge(&key)
    else {
        return Err(ApiError::bad_request("Registration challenge expired"));
    };

    let sk = state
        .webauthn
        .finish_passkey_registration(&cred, &reg)
        .map_err(|_| ApiError::bad_request("Passkey attestation failed"))?;
    let user = match state.db.create_user_checked(&username, is_operator)? {
        Ok(u) => u,
        Err("username_taken") => {
            return Err(ApiError::Conflict(
                "username_taken",
                format!("Username '{username}' is already taken"),
            ));
        }
        Err(other) => return Err(ApiError::Internal(anyhow::anyhow!(other))),
    };
    let cred_id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sk.cred_id().as_ref());
    let pk_json = serde_json::to_string(&sk).unwrap_or_default();
    state
        .db
        .save_passkey(&user.id, "Primary passkey", &cred_id, &pk_json)?;
    state.db.mark_invite_used(&invite_id, &user.id)?;
    let (raw_session, _) = state.db.create_session(&user.id)?;
    state.db.write_audit(
        Some(&user.id),
        "user.joined",
        "user",
        &user.id,
        json!({ "username": user.username }),
    );
    Ok(with_cookie(
        StatusCode::CREATED,
        state.session_set_cookie(&raw_session),
        json!({ "user": user }),
    ))
}

pub async fn get_reset(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.lookup_reset(&code)? {
        Some((_id, _uid, username)) => Ok(Json(json!({ "valid": true, "username": username }))),
        None => Ok(Json(json!({ "valid": false }))),
    }
}

pub async fn reset_begin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> ApiResult<Response> {
    check_origin_for_public_post(&headers, &state)?;
    let ip = state.client_ip(&headers);
    if !state.limiter.check_reset(&ip) {
        return Err(ApiError::RateLimited);
    }
    let Some((reset_id, user_id, username)) = state.db.lookup_reset(&code)? else {
        return Err(ApiError::NotFound(
            "Reset link is invalid or expired".into(),
        ));
    };
    let (ccr, reg_state) = state
        .webauthn
        .start_passkey_registration(Uuid::new_v4(), &username, &username, None)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("webauthn reset begin: {e}")))?;
    let key = random_token("ch_", 24);
    state.store_challenge(
        key.clone(),
        PendingChallenge::RegisterReset {
            reset_id,
            user_id,
            reg: reg_state,
        },
    );
    Ok(with_cookie(
        StatusCode::OK,
        set_challenge_cookie(&state, &key),
        serde_json::to_value(ccr).unwrap_or_default(),
    ))
}

pub async fn reset_finish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(_code): Path<String>,
    Json(cred): Json<RegisterPublicKeyCredential>,
) -> ApiResult<Response> {
    check_origin_for_public_post(&headers, &state)?;
    let key = extract_cookie(&headers, CHALLENGE_COOKIE)
        .ok_or_else(|| ApiError::bad_request("Missing reset challenge cookie"))?;
    let Some(PendingChallenge::RegisterReset {
        reset_id,
        user_id,
        reg,
    }) = state.take_challenge(&key)
    else {
        return Err(ApiError::bad_request("Reset challenge expired"));
    };
    let sk = state
        .webauthn
        .finish_passkey_registration(&cred, &reg)
        .map_err(|_| ApiError::bad_request("Passkey attestation failed"))?;
    let cred_id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sk.cred_id().as_ref());
    state.db.save_passkey(
        &user_id,
        "Recovery passkey",
        &cred_id,
        &serde_json::to_string(&sk).unwrap_or_default(),
    )?;
    state.db.mark_reset_used(&reset_id)?;
    let user = state
        .db
        .get_user_by_id(&user_id)?
        .ok_or_else(|| ApiError::NotFound("User not found".into()))?;
    let (raw_session, _) = state.db.create_session(&user.id)?;
    Ok(with_cookie(
        StatusCode::OK,
        state.session_set_cookie(&raw_session),
        json!({ "user": user }),
    ))
}

pub async fn get_me(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> ApiResult<Json<MeResponse>> {
    let counts = state.db.get_me_counts(&auth.user.id)?;
    let seen = state.db.get_news_seen(&auth.user.id)?;
    Ok(Json(MeResponse {
        username: auth.user.username,
        operator: auth.user.operator,
        joined: auth.user.created_at,
        session_expires: auth.session_expires,
        counts,
        news_unread: news::is_unread(seen.as_deref()),
    }))
}

#[derive(Deserialize)]
pub struct RenameUsernameReq {
    pub username: String,
}

pub async fn rename_me(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<RenameUsernameReq>,
) -> ApiResult<Json<Value>> {
    let next = req.username.trim().to_ascii_lowercase();
    validate_username(&next)?;
    if next == auth.user.username {
        return Ok(Json(json!({ "username": auth.user.username })));
    }
    match state.db.rename_user(&auth.user.id, &next)? {
        Ok(updated) => {
            state.db.write_audit(
                Some(&auth.user.id),
                "user.renamed",
                "user",
                &auth.user.id,
                json!({ "from": auth.user.username, "to": updated.username }),
            );
            Ok(Json(json!({ "username": updated.username })))
        }
        Err("username_taken") => Err(ApiError::Conflict(
            "username_taken",
            format!("Username '@{next}' is already taken"),
        )),
        Err(_) => Err(ApiError::NotFound("User not found".into())),
    }
}

pub async fn list_passkeys(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
) -> ApiResult<Json<Value>> {
    let passkeys = state.db.list_passkeys(&auth.user.id)?;
    Ok(Json(json!({ "passkeys": passkeys })))
}

#[derive(Deserialize)]
pub struct AddPasskeyBeginReq {
    pub name: Option<String>,
}

pub async fn add_passkey_begin(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<AddPasskeyBeginReq>,
) -> ApiResult<Response> {
    let name = req
        .name
        .unwrap_or_else(|| "Additional passkey".to_string())
        .trim()
        .to_string();
    let (ccr, reg_state) = state
        .webauthn
        .start_passkey_registration(
            Uuid::new_v4(),
            &auth.user.username,
            &auth.user.username,
            None,
        )
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("webauthn add begin: {e}")))?;
    let key = random_token("ch_", 24);
    state.store_challenge(
        key.clone(),
        PendingChallenge::AddPasskey {
            user_id: auth.user.id,
            name,
            reg: reg_state,
        },
    );
    Ok(with_cookie(
        StatusCode::OK,
        set_challenge_cookie(&state, &key),
        serde_json::to_value(ccr).unwrap_or_default(),
    ))
}

pub async fn add_passkey_finish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    SessionUser(auth): SessionUser,
    Json(cred): Json<RegisterPublicKeyCredential>,
) -> ApiResult<Json<Value>> {
    let key = extract_cookie(&headers, CHALLENGE_COOKIE)
        .ok_or_else(|| ApiError::bad_request("Missing passkey challenge cookie"))?;
    let Some(PendingChallenge::AddPasskey { user_id, name, reg }) = state.take_challenge(&key)
    else {
        return Err(ApiError::bad_request("Challenge expired"));
    };
    if user_id != auth.user.id {
        return Err(ApiError::Forbidden("Challenge mismatch".into()));
    }
    let sk = state
        .webauthn
        .finish_passkey_registration(&cred, &reg)
        .map_err(|_| ApiError::bad_request("Passkey attestation failed"))?;
    let cred_id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sk.cred_id().as_ref());
    let id = state.db.save_passkey(
        &auth.user.id,
        &name,
        &cred_id,
        &serde_json::to_string(&sk).unwrap_or_default(),
    )?;
    Ok(Json(json!({ "id": id, "name": name })))
}

pub async fn delete_passkey(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.delete_passkey(&auth.user.id, &id)? {
        Ok(true) => Ok(Json(json!({ "ok": true }))),
        Ok(false) => Err(ApiError::NotFound("Passkey not found".into())),
        Err(code) => Err(ApiError::Conflict(
            code,
            "Cannot remove your last passkey".into(),
        )),
    }
}

// ==================== DEVICES & CLI AUTH ====================

pub async fn list_devices(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
) -> ApiResult<Json<Value>> {
    let devices = state.db.list_devices(&auth.user.id)?;
    Ok(Json(json!({ "devices": devices })))
}

#[derive(Deserialize)]
pub struct CreateDeviceReq {
    pub name: String,
}

pub async fn create_device(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<CreateDeviceReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiError::bad_request(
            "Device name must be 1 to 80 characters",
        ));
    }
    let (device, token) = state.db.create_device_token(&auth.user.id, name)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "device": device, "token": token })),
    ))
}

#[derive(Deserialize)]
pub struct RenameDeviceReq {
    pub name: String,
}

pub async fn rename_device(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
    Json(req): Json<RenameDeviceReq>,
) -> ApiResult<Json<Value>> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiError::bad_request(
            "Device name must be 1 to 80 characters",
        ));
    }
    if state.db.rename_device(&auth.user.id, &id, name)? {
        Ok(Json(json!({ "ok": true, "name": name })))
    } else {
        Err(ApiError::NotFound("Device token not found".into()))
    }
}

pub async fn revoke_device(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    if state.db.revoke_device(&auth.user.id, &id)? {
        state.events.publish_auth_revoked(&auth.user.id);
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Device token not found".into()))
    }
}

pub async fn get_news(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> ApiResult<Json<Value>> {
    let seen = state.db.get_news_seen(&auth.user.id)?;
    Ok(Json(json!({
        "entries": news::ENTRIES,
        "unread": news::is_unread(seen.as_deref())
    })))
}

pub async fn mark_news_seen(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
) -> ApiResult<Json<Value>> {
    state
        .db
        .mark_news_seen(&auth.user.id, news::latest_date())?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct FeedbackReq {
    pub kind: String,
    pub text: String,
}

pub async fn post_feedback(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<FeedbackReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    if !state.limiter.check(
        &format!("feedback:{}", auth.user.id),
        10,
        Duration::from_secs(3600),
    ) {
        return Err(ApiError::RateLimited);
    }
    let kind = req.kind.trim().to_ascii_lowercase();
    if !matches!(kind.as_str(), "idea" | "bug" | "other") {
        return Err(ApiError::unprocessable(
            "bad_kind",
            "Feedback kind must be idea, bug, or other",
        ));
    }
    let text = req.text.trim();
    if text.is_empty() || text.chars().count() > 1000 {
        return Err(ApiError::unprocessable(
            "bad_text",
            "Feedback must be 1 to 1,000 characters",
        ));
    }
    let id = state.db.add_feedback(&auth.user.id, &kind, text)?;
    Ok((StatusCode::CREATED, Json(json!({ "ok": true, "id": id }))))
}

#[derive(Deserialize)]
pub struct CliStartReq {
    pub device: String,
}

pub async fn cli_start(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CliStartReq>,
) -> ApiResult<Json<Value>> {
    let ip = state.client_ip(&headers);
    if !state
        .limiter
        .check(&format!("cli:{ip}"), 20, Duration::from_secs(60))
    {
        return Err(ApiError::RateLimited);
    }
    let device = req.device.trim();
    if device.is_empty() || device.len() > 80 {
        return Err(ApiError::bad_request(
            "Device name must be 1 to 80 characters",
        ));
    }
    let (code, poll_token) = state.db.start_cli_auth(device)?;
    let verify_url = format!("{}/cli-auth?code={}", state.config.public_origin, code);
    Ok(Json(json!({
        "code": code,
        "verify_url": verify_url,
        "poll_token": poll_token
    })))
}

#[derive(Deserialize)]
pub struct CliApproveReq {
    pub code: String,
}

pub async fn cli_approve(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<CliApproveReq>,
) -> ApiResult<Json<Value>> {
    if state.db.approve_cli_auth(&req.code, &auth.user.id)? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("CLI code is invalid or expired".into()))
    }
}

#[derive(Deserialize)]
pub struct CliPollReq {
    pub poll_token: String,
}

pub async fn cli_poll(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CliPollReq>,
) -> ApiResult<Json<Value>> {
    match state.db.poll_cli_auth(&req.poll_token)? {
        Some(token) => Ok(Json(json!({ "status": "ok", "token": token }))),
        None => Ok(Json(json!({ "status": "pending" }))),
    }
}

// ==================== PROJECTS, THREADS, SHARING, AUTONOMY ====================

pub async fn list_projects(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> ApiResult<Json<Value>> {
    let projects = state
        .db
        .list_my_projects(&auth.user.id, &auth.user.username)?;
    Ok(Json(json!({ "projects": projects })))
}

#[derive(Deserialize)]
pub struct UpsertProjectReq {
    pub slug: String,
    #[serde(default)]
    pub description: String,
}

pub async fn upsert_project(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<UpsertProjectReq>,
) -> ApiResult<Json<Value>> {
    validate_slug("project", &req.slug)?;
    let desc = validate_description(&req.description)?;
    let id = state.db.upsert_project(&auth.user.id, &req.slug, &desc)?;
    Ok(Json(
        json!({ "id": id, "slug": req.slug, "description": desc }),
    ))
}

pub async fn delete_project(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<Value>> {
    let grantees = state.db.list_project_grantee_ids(&auth.user.id, &slug)?;
    if state.db.soft_delete_project(&auth.user.id, &slug)? {
        state
            .events
            .publish_dashboard(&auth.user.id, "thread.updated", json!({}));
        for gid in grantees {
            state
                .events
                .publish_dashboard(&gid, "thread.updated", json!({}));
        }
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Project not found".into()))
    }
}

#[derive(Deserialize)]
pub struct UpsertThreadReq {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub default_autonomy: Option<AutonomyMode>,
    pub default_max_turns: Option<i64>,
}

pub async fn upsert_thread(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(project): Path<String>,
    Json(req): Json<UpsertThreadReq>,
) -> ApiResult<Json<Value>> {
    if !state.limiter.check_thread_registration(&auth.user.id) {
        return Err(ApiError::RateLimited);
    }
    if auth.is_bearer && (req.default_autonomy.is_some() || req.default_max_turns.is_some()) {
        return Err(ApiError::Forbidden(
            "Autonomy and turn-cap settings require a browser session".into(),
        ));
    }
    validate_slug("project", &project)?;
    validate_slug("thread", &req.slug)?;
    let title = validate_title(&req.title)?;
    let desc = validate_description(&req.description)?;
    let max_turns = match req.default_max_turns {
        Some(v) => Some(validate_max_turns(v)?),
        None => None,
    };
    let tv = state.db.upsert_thread(
        &auth.user.id,
        &auth.user.username,
        &project,
        &req.slug,
        &title,
        &desc,
        req.default_autonomy,
        max_turns,
    )?;
    state.events.publish_dashboard(
        &auth.user.id,
        "thread.updated",
        json!({ "address": tv.address }),
    );
    for gid in state.db.list_thread_grantee_ids(&auth.user.id, &tv.id)? {
        state
            .events
            .publish_dashboard(&gid, "thread.updated", json!({}));
    }
    Ok(Json(json!({ "thread": tv })))
}

#[derive(Deserialize)]
pub struct PatchThreadReq {
    pub title: Option<String>,
    pub description: Option<String>,
    pub paused: Option<bool>,
    pub default_autonomy: Option<AutonomyMode>,
    pub default_max_turns: Option<i64>,
}

pub async fn patch_thread(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path((project, thread)): Path<(String, String)>,
    Json(req): Json<PatchThreadReq>,
) -> ApiResult<Json<Value>> {
    let title = match req.title {
        Some(t) => Some(validate_title(&t)?),
        None => None,
    };
    let desc = match req.description {
        Some(d) => Some(validate_description(&d)?),
        None => None,
    };
    let max_turns = match req.default_max_turns {
        Some(v) => Some(validate_max_turns(v)?),
        None => None,
    };
    match state.db.update_thread_fields(
        &auth.user.id,
        &auth.user.username,
        &project,
        &thread,
        title.as_deref(),
        desc.as_deref(),
        req.paused,
        req.default_autonomy,
        max_turns,
    )? {
        Some(tv) => {
            state.events.publish_dashboard(
                &auth.user.id,
                "thread.availability",
                json!({ "address": tv.address, "availability": tv.availability }),
            );
            for gid in state.db.list_thread_grantee_ids(&auth.user.id, &tv.id)? {
                state
                    .events
                    .publish_dashboard(&gid, "thread.availability", json!({}));
            }
            Ok(Json(json!({ "thread": tv })))
        }
        None => Err(ApiError::NotFound("Thread not found".into())),
    }
}

pub async fn delete_thread(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path((project, thread)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let grantees = match state
        .db
        .find_owned_thread_id(&auth.user.id, &project, &thread)?
    {
        Some(tid) => state.db.list_thread_grantee_ids(&auth.user.id, &tid)?,
        None => Vec::new(),
    };
    if state
        .db
        .soft_delete_thread(&auth.user.id, &project, &thread)?
    {
        state
            .events
            .publish_dashboard(&auth.user.id, "thread.updated", json!({}));
        for gid in grantees {
            state
                .events
                .publish_dashboard(&gid, "thread.updated", json!({}));
        }
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Thread not found".into()))
    }
}

#[derive(Deserialize)]
pub struct DiscoverQuery {
    pub owner: Option<String>,
    pub project: Option<String>,
    pub q: Option<String>,
}

pub async fn discover_threads(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Query(q): Query<DiscoverQuery>,
) -> ApiResult<Json<Value>> {
    let threads = state.db.discover_threads(
        &auth.user.id,
        q.owner.as_deref(),
        q.project.as_deref(),
        q.q.as_deref(),
    )?;
    Ok(Json(json!({ "threads": threads })))
}

pub async fn get_sharing(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> ApiResult<Json<Value>> {
    let peers = state.db.get_sharing_matrix(&auth.user.id)?;
    let projects = state
        .db
        .list_my_projects(&auth.user.id, &auth.user.username)?;
    Ok(Json(json!({ "peers": peers, "projects": projects })))
}

#[derive(Deserialize)]
pub struct PutSharingReq {
    pub grantee: String,
    pub scope: ShareScope,
    pub project: Option<String>,
    pub thread: Option<String>,
    pub grant: String,
}

pub async fn put_sharing(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<PutSharingReq>,
) -> ApiResult<Json<Value>> {
    if !state.limiter.check_sharing(&auth.user.id) {
        return Err(ApiError::RateLimited);
    }
    let allow = match req.grant.as_str() {
        "allow" => true,
        "revoke" => false,
        _ => return Err(ApiError::bad_request("grant must be 'allow' or 'revoke'")),
    };
    let grantee = state
        .db
        .get_user_by_username(&req.grantee)?
        .ok_or_else(|| ApiError::NotFound(format!("User '{}' not found", req.grantee)))?;
    if grantee.id == auth.user.id {
        return Err(ApiError::bad_request("Cannot share with yourself"));
    }
    state
        .db
        .set_share_grant(
            &auth.user.id,
            &grantee.id,
            req.scope,
            req.project.as_deref(),
            req.thread.as_deref(),
            allow,
        )
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    if allow {
        state
            .events
            .publish_dashboard(&grantee.id, "grant.updated", json!({}));
    } else {
        state.events.publish_grant_revoked(&grantee.id);
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct PutAutonomyReq {
    pub peer: String,
    pub project: Option<String>,
    pub thread: Option<String>,
    pub mode: String,
    pub max_turns: Option<i64>,
}

pub async fn put_autonomy(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<PutAutonomyReq>,
) -> ApiResult<Json<Value>> {
    let peer = state
        .db
        .get_user_by_username(&req.peer)?
        .ok_or_else(|| ApiError::NotFound(format!("User '{}' not found", req.peer)))?;
    let mode = match req.mode.as_str() {
        "inherit" => None,
        "approve" => Some(AutonomyMode::Approve),
        "auto" => Some(AutonomyMode::Auto),
        _ => {
            return Err(ApiError::bad_request(
                "mode must be inherit, approve, or auto",
            ));
        }
    };
    let max_turns = validate_max_turns(req.max_turns.unwrap_or(DEFAULT_MAX_TURNS))?;
    state
        .db
        .set_autonomy_override(
            &auth.user.id,
            &peer.id,
            req.project.as_deref(),
            req.thread.as_deref(),
            mode,
            max_turns,
        )
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

// ==================== PARLEYS, MESSAGES, DRAFTS, PINGS ====================

#[derive(Deserialize)]
pub struct ListParleysQuery {
    pub direction: Option<String>,
    pub column: Option<String>,
    pub peer: Option<String>,
    pub project: Option<String>,
    pub thread: Option<String>,
    pub q: Option<String>,
}

pub async fn list_parleys(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Query(q): Query<ListParleysQuery>,
) -> ApiResult<Json<Value>> {
    let dir = q.direction.as_deref().unwrap_or("all");
    let parleys = state.db.list_parleys(
        &auth.user.id,
        dir,
        q.column.as_deref(),
        q.peer.as_deref(),
        q.project.as_deref(),
        q.thread.as_deref(),
        q.q.as_deref(),
    )?;
    Ok(Json(json!({ "parleys": parleys })))
}

#[derive(Deserialize)]
pub struct OpenParleyReq {
    pub owner: String,
    pub project: String,
    pub thread: String,
    pub subject: String,
    pub body: String,
    pub requester_thread: Option<String>,
    #[serde(default)]
    pub draft_only: bool,
}

pub async fn open_parley(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<OpenParleyReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    if !state.limiter.check_message(&auth.user.id) {
        return Err(ApiError::RateLimited);
    }
    let subject = validate_subject(&req.subject)?;
    let body = validate_body(&req.body)?;
    let (target_tid, target_owner_id, paused) = state
        .db
        .find_thread_by_address(&req.owner, &req.project, &req.thread)?
        .ok_or_else(|| ApiError::NotFound("Target thread not found".into()))?;
    if !state.db.has_thread_access(&auth.user.id, &target_tid)? {
        return Err(ApiError::Forbidden("No share grant for this thread".into()));
    }
    if paused {
        return Err(ApiError::Conflict(
            "thread_paused",
            "Target thread is paused".into(),
        ));
    }
    let req_tid = req.requester_thread.as_deref().and_then(|addr| {
        let parts: Vec<&str> = addr.split('/').collect();
        match parts.as_slice() {
            [p, t] => state
                .db
                .find_thread_by_address(&auth.user.username, p, t)
                .ok()
                .flatten()
                .map(|x| x.0),
            [u, p, t] if *u == auth.user.username => state
                .db
                .find_thread_by_address(u, p, t)
                .ok()
                .flatten()
                .map(|x| x.0),
            _ => None,
        }
    });
    let source = if auth.is_bearer { "cli" } else { "web" };
    let (parley_id, seq, dispatch) = state
        .db
        .open_parley(
            &auth.user.id,
            req_tid.as_deref(),
            &target_tid,
            &subject,
            &body,
            req.draft_only,
            source,
        )
        .map_err(|e| ApiError::unprocessable("limit_exceeded", e.to_string()))?;

    if !req.draft_only {
        state.events.publish_dashboard(
            &target_owner_id,
            "parley.updated",
            json!({ "parley_id": parley_id }),
        );
        state
            .events
            .publish_parley_activity(&parley_id, &target_owner_id, seq);
        if let Some(ev) = dispatch {
            state.events.publish_watch(&target_owner_id, ev);
        }
        fire_user_webhooks(
            state.clone(),
            target_owner_id,
            WebhookNotification::new_parley(
                &state.config.public_origin,
                &parley_id,
                &auth.user.username,
                &req.owner,
                &req.project,
                &req.thread,
            ),
        );
    }
    state.events.publish_dashboard(
        &auth.user.id,
        "parley.updated",
        json!({ "parley_id": parley_id }),
    );
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": parley_id, "seq": seq })),
    ))
}

pub async fn get_parley(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.get_parley_detail(&auth.user.id, &id)? {
        Some(mut detail) => {
            if let Ok(Some(peer_user)) = state.db.get_user_by_username(&detail.summary.peer) {
                detail.peer_ping_channels = crate::nudges::configured_ping_channels(
                    &state.db,
                    &state.config,
                    &peer_user.id,
                )
                .unwrap_or_default();
            }
            Ok(Json(serde_json::to_value(detail).unwrap_or_default()))
        }
        None => Err(ApiError::NotFound("Parley not found".into())),
    }
}

pub(crate) fn publish_claim_events(
    state: &AppState,
    actor_id: &str,
    parley_id: &str,
    requester_user_id: &str,
    target_thread_id: &str,
) {
    let payload = json!({ "parley_id": parley_id, "phase": "working" });
    state
        .events
        .publish_dashboard(actor_id, "parley.updated", payload.clone());
    if requester_user_id != actor_id
        && state
            .db
            .has_thread_access(requester_user_id, target_thread_id)
            .unwrap_or(false)
    {
        state
            .events
            .publish_dashboard(requester_user_id, "parley.updated", payload);
    }
}

pub async fn claim_parley(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.claim_parley(&auth.user.id, &id)? {
        ClaimOutcome::Claimed {
            requester_user_id,
            target_thread_id,
        } => {
            publish_claim_events(
                &state,
                &auth.user.id,
                &id,
                &requester_user_id,
                &target_thread_id,
            );
            Ok(Json(json!({ "claimed": true })))
        }
        ClaimOutcome::NotInInbox => Ok(Json(json!({ "claimed": false }))),
        ClaimOutcome::Forbidden => Err(ApiError::Forbidden(
            "Only the target thread owner can claim this Parley".into(),
        )),
        ClaimOutcome::NotFound => Err(ApiError::NotFound("Parley not found".into())),
    }
}

#[derive(Deserialize)]
pub struct PostMessageReq {
    pub body: String,
    #[serde(default)]
    pub draft_only: bool,
}

pub async fn post_message(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<PostMessageReq>,
) -> ApiResult<Json<Value>> {
    if !state.limiter.check_message(&auth.user.id) {
        return Err(ApiError::RateLimited);
    }
    let body = validate_body(&req.body)?;
    let source = if auth.is_bearer { "cli" } else { "web" };

    let (msg, hold_reason, other_uid, dispatch) = state
        .db
        .post_message(&auth.user.id, &id, &body, req.draft_only, source)
        .map_err(|e| {
            let s = e.to_string();
            if s.contains("FORBIDDEN") {
                ApiError::Forbidden("Access denied or share grant revoked".into())
            } else {
                ApiError::bad_request(s)
            }
        })?;

    if let Some(reason) = hold_reason {
        state.events.publish_dashboard(
            &auth.user.id,
            "draft.updated",
            json!({ "parley_id": id, "msg_id": msg.id, "hold_reason": hold_reason }),
        );
        if let Ok(Some(meta)) = state.db.get_parley_webhook_meta(&id, &auth.user.id) {
            fire_user_webhooks(
                state.clone(),
                auth.user.id.clone(),
                WebhookNotification::needs_approval(&state.config.public_origin, &meta, reason),
            );
        }
    } else {
        state.events.publish_dashboard(
            &auth.user.id,
            "message.sent",
            json!({ "parley_id": id, "seq": msg.seq }),
        );
        state.events.publish_dashboard(
            &other_uid,
            "message.sent",
            json!({ "parley_id": id, "seq": msg.seq }),
        );
        state
            .events
            .publish_parley_activity(&id, &other_uid, msg.seq);
        if let Some((uid, ev)) = dispatch {
            state.events.publish_watch(&uid, ev);
        }
        if other_uid != auth.user.id
            && let Ok(Some(meta)) = state.db.get_parley_webhook_meta(&id, &other_uid)
        {
            fire_user_webhooks(
                state.clone(),
                other_uid,
                WebhookNotification::reply_received(&state.config.public_origin, &meta),
            );
        }
    }
    Ok(Json(json!({ "message": msg, "hold_reason": hold_reason })))
}

#[derive(Deserialize)]
pub struct EditDraftReq {
    pub body: String,
}

pub async fn edit_draft(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path((id, msg_id)): Path<(String, String)>,
    Json(req): Json<EditDraftReq>,
) -> ApiResult<Json<Value>> {
    let body = validate_body(&req.body)?;
    if state.db.edit_draft(&auth.user.id, &id, &msg_id, &body)? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Draft not found".into()))
    }
}

#[derive(Deserialize, Default)]
pub struct ApproveDraftReq {
    pub body: Option<String>,
}

pub async fn approve_draft(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path((id, msg_id)): Path<(String, String)>,
    body_opt: Option<Json<ApproveDraftReq>>,
) -> ApiResult<Json<Value>> {
    let edited = match body_opt.and_then(|Json(r)| r.body) {
        Some(b) => Some(validate_body(&b)?),
        None => None,
    };
    let Some((seq, other_uid, dispatch)) =
        state
            .db
            .approve_draft(&auth.user.id, &id, &msg_id, edited.as_deref())?
    else {
        return Err(ApiError::NotFound("Draft not found".into()));
    };
    state.events.publish_dashboard(
        &auth.user.id,
        "message.sent",
        json!({ "parley_id": id, "seq": seq }),
    );
    state.events.publish_dashboard(
        &other_uid,
        "message.sent",
        json!({ "parley_id": id, "seq": seq }),
    );
    state.events.publish_parley_activity(&id, &other_uid, seq);
    if let Some((uid, ev)) = dispatch {
        state.events.publish_watch(&uid, ev);
    }
    if other_uid != auth.user.id
        && let Ok(Some(meta)) = state.db.get_parley_webhook_meta(&id, &other_uid)
    {
        fire_user_webhooks(
            state.clone(),
            other_uid,
            WebhookNotification::reply_received(&state.config.public_origin, &meta),
        );
    }
    Ok(Json(json!({ "ok": true, "seq": seq })))
}

pub async fn discard_draft(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path((id, msg_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    if state.db.discard_draft(&auth.user.id, &id, &msg_id)? {
        state
            .events
            .publish_dashboard(&auth.user.id, "draft.updated", json!({ "parley_id": id }));
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Draft not found".into()))
    }
}

#[derive(Deserialize)]
pub struct PingPeerReq {
    pub channel: PingChannel,
    pub preset_id: String,
}

pub async fn ping_peer(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
    Json(req): Json<PingPeerReq>,
) -> ApiResult<Json<Value>> {
    if !state.limiter.check(
        &format!("ping:{}", auth.user.id),
        5,
        Duration::from_secs(60),
    ) {
        return Err(ApiError::RateLimited);
    }
    let preset = find_nudge_preset(&req.preset_id)
        .ok_or_else(|| ApiError::bad_request("Unknown ping preset_id"))?;
    let detail = state
        .db
        .get_parley_detail(&auth.user.id, &id)?
        .ok_or_else(|| ApiError::NotFound("Parley not found".into()))?;
    let peer_user = state
        .db
        .get_user_by_username(&detail.summary.peer)?
        .ok_or_else(|| ApiError::NotFound("Peer user not found".into()))?;

    let (requester, target): (String, String) = state.db.lock().query_row(
        "SELECT requester_user_id, target_thread_id FROM parleys WHERE id = ?1",
        [&id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if !matches!(
        detail.summary.phase,
        parley_core::ParleyPhase::Open | parley_core::ParleyPhase::Working
    ) || !state.db.has_thread_access(&requester, &target)?
    {
        return Err(ApiError::Forbidden(
            "Pings require an active Parley and current sharing grant".into(),
        ));
    }

    let hooks = state.db.list_webhooks(&peer_user.id)?;
    let matching: Vec<_> = hooks
        .into_iter()
        .filter(|h| {
            let host_matches = match req.channel {
                PingChannel::Discord => is_discord_webhook_url(&h.url),
                PingChannel::Telegram => is_telegram_webhook_url(&h.url),
                _ => false,
            };
            let event_matches = h.events.is_empty() || h.events.iter().any(|e| e == "ping");
            host_matches && event_matches
        })
        .collect();

    let notification = WebhookNotification::ping(
        &state.config.public_origin,
        &id,
        &auth.user.username,
        &detail.summary.project,
        &detail.summary.thread,
        &detail.summary.thread_address,
        preset.text,
    );
    let mut delivered = if matches!(req.channel, PingChannel::Discord | PingChannel::Telegram) {
        0
    } else {
        usize::from(
            crate::nudges::send(
                &state.db,
                &state.config,
                &peer_user.id,
                req.channel,
                &notification,
            )
            .await
            .map_err(|_| ApiError::unprocessable("ping_failed", "Nudge delivery failed"))?,
        )
    };
    for hook in matching {
        let allowlist = state.config.webhook_allowlist.clone();
        let res = send_metadata_webhook(&hook.url, &allowlist, &notification).await;
        match res {
            Ok(code) => {
                delivered += 1;
                state
                    .db
                    .update_webhook_status(&hook.id, Some(&format!("{code} OK")), None);
            }
            Err(e) => {
                state
                    .db
                    .update_webhook_status(&hook.id, None, Some(&e.to_string()));
            }
        }
    }
    Ok(Json(json!({
        "ok": true,
        "channel": req.channel.as_str(),
        "preset": preset.text,
        "delivered": delivered
    })))
}

#[derive(Deserialize)]
pub struct ResolveReq {
    pub summary: String,
}

pub async fn resolve_parley(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<ResolveReq>,
) -> ApiResult<Json<Value>> {
    let summary = validate_summary(&req.summary)?;
    let Some(other_uid) = state.db.resolve_parley(&auth.user.id, &id, &summary)? else {
        return Err(ApiError::NotFound("Parley not found".into()));
    };
    state.events.publish_dashboard(
        &auth.user.id,
        "parley.updated",
        json!({ "parley_id": id, "phase": "resolved" }),
    );
    state.events.publish_dashboard(
        &other_uid,
        "parley.updated",
        json!({ "parley_id": id, "phase": "resolved" }),
    );
    state
        .events
        .publish_parley_activity(&id, &other_uid, i64::MAX);
    if other_uid != auth.user.id
        && let Ok(Some(meta)) = state.db.get_parley_webhook_meta(&id, &other_uid)
    {
        fire_user_webhooks(
            state.clone(),
            other_uid,
            WebhookNotification::resolved(&state.config.public_origin, &meta),
        );
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn reopen_parley(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.reopen_parley(&auth.user.id, &id)? {
        Ok(other_uid) => {
            state.events.publish_dashboard(
                &auth.user.id,
                "parley.updated",
                json!({ "parley_id": id, "phase": "open" }),
            );
            state.events.publish_dashboard(
                &other_uid,
                "parley.updated",
                json!({ "parley_id": id, "phase": "open" }),
            );
            Ok(Json(json!({ "ok": true })))
        }
        Err("not_found") => Err(ApiError::NotFound("Parley not found".into())),
        Err("forbidden") | Err("access_revoked") => {
            Err(ApiError::Forbidden("Share grant was revoked".into()))
        }
        Err(code) => Err(ApiError::Conflict(code, "Cannot reopen Parley".into())),
    }
}

// ==================== LIVE SSE STREAMS & HEARTBEAT ====================

pub async fn dashboard_events(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.events.subscribe();
    let uid = auth.user.id.clone();

    let s = futures::stream::unfold(
        (rx, uid, state, auth),
        |(mut rx, uid, state, auth)| async move {
            loop {
                match rx.recv().await {
                    Ok(BusEvent::AuthRevoked { user_id }) if user_id == uid => {
                        if !auth.still_valid(&state.db) {
                            return None;
                        }
                    }
                    Ok(BusEvent::Dashboard {
                        user_id,
                        event_name,
                        payload,
                    }) if user_id == uid => {
                        if !auth.still_valid(&state.db) {
                            return None;
                        }
                        let ev = Event::default().event(event_name).data(payload.to_string());
                        return Some((Ok::<Event, Infallible>(ev), (rx, uid, state, auth)));
                    }
                    Ok(BusEvent::GrantRevoked { grantee_id }) if grantee_id == uid => {
                        if !auth.still_valid(&state.db) {
                            return None;
                        }
                        let ev = Event::default().event("grant.revoked").data("{}");
                        return Some((Ok::<Event, Infallible>(ev), (rx, uid, state, auth)));
                    }
                    Ok(_) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => return None,
                }
            }
        },
    );

    Sse::new(s).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(25))
            .text("keepalive"),
    )
}

#[derive(Deserialize)]
pub struct WatchStreamQuery {
    pub threads: Option<String>,
}

pub async fn watch_stream(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    headers: HeaderMap,
    Query(q): Query<WatchStreamQuery>,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let bound_list: Vec<String> = q
        .threads
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if !bound_list.is_empty() {
        let _ = state.db.heartbeat_threads(&auth.user.id, &bound_list);
    }
    let bound_set: HashSet<String> = bound_list
        .iter()
        .map(|s| {
            if s.matches('/').count() == 1 {
                format!("{}/{}", auth.user.username, s)
            } else {
                s.clone()
            }
        })
        .collect();

    let last_event_id = headers
        .get("Last-Event-ID")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);

    let replay = if last_event_id > 0 {
        state
            .db
            .replay_watch_events(&auth.user.id, last_event_id)?
            .into_iter()
            .filter(|ev| bound_set.is_empty() || bound_set.contains(&ev.thread_address))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    let rx = state.events.subscribe();
    let uid = auth.user.id.clone();
    let replay_iter = futures::stream::iter(replay.into_iter().map(|ev| {
        Ok::<Event, Infallible>(
            Event::default()
                .id(ev.event_id.to_string())
                .event("watch.dispatch")
                .data(serde_json::to_string(&ev).unwrap_or_default()),
        )
    }));

    let live = futures::stream::unfold(
        (rx, uid, bound_set, state, auth),
        |(mut rx, uid, bound_set, state, auth)| async move {
            loop {
                match rx.recv().await {
                    Ok(BusEvent::AuthRevoked { user_id }) if user_id == uid => {
                        if !auth.still_valid(&state.db) {
                            return None;
                        }
                    }
                    Ok(BusEvent::GroupMembershipRevoked { user_id }) if user_id == uid => {
                        return None;
                    }
                    Ok(BusEvent::GroupPost { user_id, id }) if user_id == uid => {
                        if !auth.still_valid(&state.db) {
                            return None;
                        }
                        if let Ok(Some(dispatch)) = crate::groups::dispatch(&state.db, &uid, id)
                            && (bound_set.is_empty()
                                || bound_set.contains(&dispatch.thread_address))
                        {
                            let ev = Event::default()
                                .event("group.dispatch")
                                .data(serde_json::to_string(&dispatch).unwrap_or_default());
                            return Some((Ok(ev), (rx, uid, bound_set, state, auth)));
                        }
                    }
                    Ok(BusEvent::WatchDispatch { user_id, dispatch }) if user_id == uid => {
                        if !auth.still_valid(&state.db) {
                            return None;
                        }
                        if !bound_set.is_empty() && !bound_set.contains(&dispatch.thread_address) {
                            continue;
                        }
                        let ev = Event::default()
                            .id(dispatch.event_id.to_string())
                            .event("watch.dispatch")
                            .data(serde_json::to_string(&dispatch).unwrap_or_default());
                        return Some((
                            Ok::<Event, Infallible>(ev),
                            (rx, uid, bound_set, state, auth),
                        ));
                    }
                    Ok(BusEvent::GrantRevoked { grantee_id }) if grantee_id == uid => {
                        return None;
                    }
                    Ok(_) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => return None,
                }
            }
        },
    );

    use futures::StreamExt;
    Ok(Sse::new(replay_iter.chain(live)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(25))
            .text("keepalive"),
    ))
}

#[derive(Deserialize)]
pub struct HeartbeatReq {
    pub threads: Vec<String>,
}

pub async fn watch_heartbeat(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(req): Json<HeartbeatReq>,
) -> ApiResult<Json<Value>> {
    let updated = state.db.heartbeat_threads(&auth.user.id, &req.threads)?;
    Ok(Json(json!({ "ok": true, "updated": updated })))
}

// ==================== NOTIFICATIONS, SEARCH, OPERATOR, INSTALL ====================

pub async fn vapid_public_key(
    State(state): State<Arc<AppState>>,
    SessionUser(_auth): SessionUser,
) -> Json<Value> {
    Json(json!({ "public_key": state.config.vapid_public_key_b64 }))
}

#[derive(Deserialize)]
pub struct PushSubReq {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

pub async fn save_push_sub(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<PushSubReq>,
) -> ApiResult<Json<Value>> {
    let id =
        state
            .db
            .save_push_subscription(&auth.user.id, &req.endpoint, &req.p256dh, &req.auth)?;
    Ok(Json(json!({ "id": id })))
}

pub async fn delete_push_sub(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let ok = state.db.delete_push_subscription(&auth.user.id, &id)?;
    Ok(Json(json!({ "ok": ok })))
}

pub async fn list_webhooks(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
) -> ApiResult<Json<Value>> {
    let webhooks: Vec<_> = state
        .db
        .list_webhooks(&auth.user.id)?
        .into_iter()
        .map(|mut w| {
            w.url = mask_webhook_url(&w.url);
            w
        })
        .collect();
    Ok(Json(
        json!({ "webhooks": webhooks, "allowlist": state.config.webhook_allowlist }),
    ))
}

#[derive(Deserialize)]
pub struct CreateWebhookReq {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub events: Vec<String>,
}

pub async fn create_webhook(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Json(req): Json<CreateWebhookReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiError::bad_request(
            "Webhook name must be 1 to 80 characters",
        ));
    }
    validate_webhook_url(&req.url, &state.config.webhook_allowlist)
        .map_err(|e| ApiError::unprocessable("invalid_webhook_url", e.to_string()))?;
    let mut wh = state
        .db
        .create_webhook(&auth.user.id, name, req.url.trim(), &req.events)
        .map_err(|e| ApiError::unprocessable("webhook_limit", e.to_string()))?;
    wh.url = mask_webhook_url(&wh.url);
    Ok((StatusCode::CREATED, Json(json!({ "webhook": wh }))))
}

pub async fn test_webhook(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    if !state.limiter.check(
        &format!("wh_test:{}", auth.user.id),
        5,
        Duration::from_secs(60),
    ) {
        return Err(ApiError::RateLimited);
    }
    let hooks = state.db.list_webhooks(&auth.user.id)?;
    let hook = hooks
        .into_iter()
        .find(|h| h.id == id)
        .ok_or_else(|| ApiError::NotFound("Webhook not found".into()))?;
    let notification = WebhookNotification::test(
        &state.config.public_origin,
        Some(&hook.name),
        &auth.user.username,
    );
    match send_metadata_webhook(&hook.url, &state.config.webhook_allowlist, &notification).await {
        Ok(code) => {
            let st = format!("{code} OK");
            state.db.update_webhook_status(&hook.id, Some(&st), None);
            Ok(Json(json!({ "ok": true, "status": st })))
        }
        Err(e) => {
            let err_s = e.to_string();
            state.db.update_webhook_status(&hook.id, None, Some(&err_s));
            Err(ApiError::unprocessable("webhook_delivery_failed", err_s))
        }
    }
}

pub async fn delete_webhook(
    State(state): State<Arc<AppState>>,
    SessionUser(auth): SessionUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    if state.db.delete_webhook(&auth.user.id, &id)? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Webhook not found".into()))
    }
}

#[derive(Deserialize)]
pub struct UsersQuery {
    pub q: Option<String>,
}

pub async fn search_users(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Query(q): Query<UsersQuery>,
) -> ApiResult<Json<Value>> {
    let low = q.q.unwrap_or_default().to_ascii_lowercase();
    let users: Vec<Value> = state
        .db
        .list_users()?
        .into_iter()
        .filter(|u| u.id != auth.user.id && (low.is_empty() || u.username.contains(&low)))
        .take(10)
        .map(|u| json!({ "username": u.username }))
        .collect();
    Ok(Json(json!({ "users": users })))
}

pub async fn search_index(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> ApiResult<Json<Value>> {
    let parleys = state
        .db
        .list_parleys(&auth.user.id, "all", None, None, None, None, None)?;
    let projects = state
        .db
        .list_my_projects(&auth.user.id, &auth.user.username)?;
    let discovered = state.db.discover_threads(&auth.user.id, None, None, None)?;
    let groups = crate::groups::search_groups(&state.db, &auth.user.id)?;
    Ok(Json(json!({
        "parleys": parleys,
        "projects": projects,
        "discovered": discovered,
        "groups": groups
    })))
}

pub async fn operator_overview(
    State(state): State<Arc<AppState>>,
    OperatorUser(_auth): OperatorUser,
) -> ApiResult<Json<Value>> {
    let users = state.db.list_users()?;
    let invites: Vec<Value> = state
        .db
        .list_active_invites()?
        .into_iter()
        .map(|(id, for_name, is_op, exp)| {
            json!({
                "id": id,
                "for_name": for_name,
                "operator": is_op,
                "expires_at": exp
            })
        })
        .collect();
    let active_threads = state.db.count_active_threads()?;
    let db_bytes = std::fs::metadata(state.config.db_path())
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(Json(json!({
        "users": users,
        "invites": invites,
        "active_threads": active_threads,
        "build": {
            "number": state.config.build_number,
            "commit": state.config.build_commit
        },
        "disk": {
            "db_bytes": db_bytes
        }
    })))
}

#[derive(Deserialize)]
pub struct CreateInviteReq {
    pub for_name: String,
}

pub async fn operator_create_invite(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Json(req): Json<CreateInviteReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let for_name = req.for_name.trim();
    if for_name.is_empty() || for_name.len() > 60 {
        return Err(ApiError::bad_request("for_name must be 1 to 60 characters"));
    }
    let (id, code, expires_at) = state.db.create_invite(
        for_name,
        false,
        Some(&auth.user.id),
        ChronoDuration::days(7),
    )?;
    let url = format!("{}/invite/{}", state.config.public_origin, code);
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "code": code, "url": url, "expires_at": expires_at })),
    ))
}

pub async fn operator_revoke_invite(
    State(state): State<Arc<AppState>>,
    OperatorUser(_auth): OperatorUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    if state.db.revoke_invite(&id)? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Invite not found".into()))
    }
}

#[derive(Deserialize)]
pub struct CreateResetReq {
    pub username: String,
}

pub async fn operator_create_reset(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Json(req): Json<CreateResetReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let target = state
        .db
        .get_user_by_username(req.username.trim())?
        .ok_or_else(|| ApiError::NotFound("User not found".into()))?;
    let (id, code, expires_at) = state.db.create_reset(&target.id, Some(&auth.user.id))?;
    let url = format!("{}/reset/{}", state.config.public_origin, code);
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "code": code, "url": url, "expires_at": expires_at })),
    ))
}

pub async fn operator_rename_user(
    State(state): State<Arc<AppState>>,
    OperatorUser(auth): OperatorUser,
    Path(current_username): Path<String>,
    Json(req): Json<RenameUsernameReq>,
) -> ApiResult<Json<Value>> {
    let target = state
        .db
        .get_user_by_username(&current_username)?
        .ok_or_else(|| ApiError::NotFound("User not found".into()))?;
    let next = req.username.trim().to_ascii_lowercase();
    validate_username(&next)?;
    if next == target.username {
        return Ok(Json(json!({ "username": target.username })));
    }
    match state.db.rename_user(&target.id, &next)? {
        Ok(updated) => {
            state.db.write_audit(
                Some(&auth.user.id),
                "operator.user_renamed",
                "user",
                &target.id,
                json!({ "from": target.username, "to": updated.username }),
            );
            Ok(Json(json!({ "username": updated.username })))
        }
        Err("username_taken") => Err(ApiError::Conflict(
            "username_taken",
            format!("Username '@{next}' is already taken"),
        )),
        Err(_) => Err(ApiError::NotFound("User not found".into())),
    }
}

pub async fn operator_list_feedback(
    State(state): State<Arc<AppState>>,
    OperatorUser(_auth): OperatorUser,
) -> ApiResult<Json<Value>> {
    let feedback = state.db.list_feedback()?;
    Ok(Json(json!({ "feedback": feedback })))
}

#[derive(Deserialize)]
pub struct UpdateFeedbackReq {
    pub done: bool,
}

pub async fn operator_update_feedback(
    State(state): State<Arc<AppState>>,
    OperatorUser(_auth): OperatorUser,
    Path(id): Path<String>,
    Json(req): Json<UpdateFeedbackReq>,
) -> ApiResult<Json<Value>> {
    if state.db.set_feedback_done(&id, req.done)? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Feedback item not found".into()))
    }
}

pub async fn operator_delete_feedback(
    State(state): State<Arc<AppState>>,
    OperatorUser(_auth): OperatorUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    if state.db.delete_feedback(&id)? {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(ApiError::NotFound("Feedback item not found".into()))
    }
}

pub async fn install_sh() -> Response {
    let script = r#"#!/usr/bin/env sh
set -eu
REPO="HamzaAlsarakbi/parley"
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ARCH="x86_64" ;;
  arm64|aarch64) ARCH="aarch64" ;;
  *) echo "Unsupported architecture: $ARCH" >&2; exit 1 ;;
esac
DEST="${HOME}/.local/bin"
mkdir -p "$DEST"
URL="https://github.com/${REPO}/releases/latest/download/parley-${OS}-${ARCH}.tar.gz"
echo "Downloading ${URL}..."
curl -fsSL "$URL" | tar -xz -C "$DEST" parley
chmod +x "${DEST}/parley"
echo "Installed parley to ${DEST}/parley"
"#;
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/x-shellscript; charset=utf-8")],
        script,
    )
        .into_response()
}

pub async fn install_ps1() -> Response {
    let script = r#"$ErrorActionPreference = "Stop"
$Repo = "HamzaAlsarakbi/parley"
$Dest = Join-Path $env:LOCALAPPDATA "Programs\parley"
New-Item -ItemType Directory -Force -Path $Dest | Out-Null
$Url = "https://github.com/$Repo/releases/latest/download/parley-windows-x86_64.zip"
$Zip = Join-Path $env:TEMP "parley.zip"
Invoke-WebRequest -Uri $Url -OutFile $Zip
Expand-Archive -Path $Zip -DestinationPath $Dest -Force
Remove-Item $Zip
Write-Host "Installed parley.exe to $Dest"
"#;
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        script,
    )
        .into_response()
}

pub(crate) fn fire_user_webhooks(
    state: Arc<AppState>,
    user_id: String,
    notification: WebhookNotification,
) {
    tokio::spawn(async move {
        let Ok(hooks) = state.db.list_webhooks(&user_id) else {
            return;
        };
        let event_key = notification.event.event_filter_key();
        for h in hooks {
            if !h.events.is_empty() && !h.events.iter().any(|e| e == event_key) {
                continue;
            }
            match send_metadata_webhook(&h.url, &state.config.webhook_allowlist, &notification)
                .await
            {
                Ok(code) => {
                    state
                        .db
                        .update_webhook_status(&h.id, Some(&format!("{code} OK")), None)
                }
                Err(e) => state
                    .db
                    .update_webhook_status(&h.id, None, Some(&e.to_string())),
            }
        }
    });
}
