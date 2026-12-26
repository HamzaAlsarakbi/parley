use crate::config::Config;
use crate::db::Db;
use crate::error::{ApiError, ApiResult};
use crate::events::EventHub;
use crate::ratelimit::RateLimiter;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, header};
use chrono::{DateTime, Utc};
use parley_core::UserSummary;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use webauthn_rs::prelude::*;

pub enum PendingChallenge {
    Login(DiscoverableAuthentication),
    RegisterInvite {
        invite_id: String,
        username: String,
        is_operator: bool,
        reg: PasskeyRegistration,
    },
    RegisterReset {
        reset_id: String,
        user_id: String,
        reg: PasskeyRegistration,
    },
    AddPasskey {
        user_id: String,
        name: String,
        reg: PasskeyRegistration,
    },
}

pub struct AppState {
    pub config: Config,
    pub db: Db,
    pub events: EventHub,
    pub limiter: RateLimiter,
    pub webauthn: Webauthn,
    pub challenges: Mutex<HashMap<String, (PendingChallenge, Instant)>>,
}

impl AppState {
    pub fn new(config: Config) -> anyhow::Result<Arc<Self>> {
        let db = Db::open(&config.db_path())?;
        let webauthn = WebauthnBuilder::new(&config.rp_id, &config.public_url)?
            .rp_name("Parley")
            .build()?;
        Ok(Arc::new(Self {
            config,
            db,
            events: EventHub::new(),
            limiter: RateLimiter::new(),
            webauthn,
            challenges: Mutex::new(HashMap::new()),
        }))
    }

    pub fn store_challenge(&self, key: String, ch: PendingChallenge) {
        let mut map = self.challenges.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, (_, exp)| *exp > now);
        map.insert(key, (ch, now + Duration::from_secs(300)));
    }

    pub fn take_challenge(&self, key: &str) -> Option<PendingChallenge> {
        let mut map = self.challenges.lock().unwrap_or_else(|e| e.into_inner());
        let (ch, exp) = map.remove(key)?;
        if Instant::now() > exp {
            return None;
        }
        Some(ch)
    }

    pub fn session_set_cookie(&self, raw_token: &str) -> String {
        let name = self.config.session_cookie_name();
        let max_age = 30 * 24 * 60 * 60;
        if self.config.is_localhost {
            format!("{name}={raw_token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}")
        } else {
            format!("{name}={raw_token}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={max_age}")
        }
    }

    pub fn clear_session_cookie(&self) -> String {
        let name = self.config.session_cookie_name();
        if self.config.is_localhost {
            format!("{name}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
        } else {
            format!("{name}=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0")
        }
    }

    pub fn client_ip(&self, headers: &HeaderMap) -> String {
        if let Some(ref h) = self.config.client_ip_header
            && let Some(v) = headers.get(h).and_then(|x| x.to_str().ok())
        {
            return v.trim().to_string();
        }
        "local".to_string()
    }
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == name
            && !v.trim().is_empty()
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user: UserSummary,
    pub is_bearer: bool,
    pub device_id: Option<String>,
    pub session_expires: Option<DateTime<Utc>>,
    pub raw_session: Option<String>,
}

impl AuthUser {
    pub(crate) fn still_valid(&self, db: &Db) -> bool {
        if let Some(id) = &self.device_id {
            return db
                .lock()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM device_tokens WHERE id = ?1 AND user_id = ?2 AND revoked_at IS NULL)",
                    [id, &self.user.id],
                    |r| r.get(0),
                )
                .unwrap_or(false);
        }
        self.raw_session.as_ref().is_some_and(|session| {
            matches!(
                db.lookup_session(session),
                Ok(Some((user, _))) if user.id == self.user.id
            )
        })
    }
}

impl FromRequestParts<Arc<AppState>> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        // Bearer auth takes precedence and ignores cookies & Origin checks (SPEC invariant 5)
        if let Some(auth_hdr) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            && let Some((scheme, rest)) = auth_hdr.trim().split_once(' ')
            && scheme.eq_ignore_ascii_case("Bearer")
        {
            let token = rest.trim();
            if let Some((user, device_id)) = state.db.lookup_device_token(token)? {
                return Ok(AuthUser {
                    user,
                    is_bearer: true,
                    device_id: Some(device_id),
                    session_expires: None,
                    raw_session: None,
                });
            }
            return Err(ApiError::Unauthorized(
                "Invalid or revoked device token".into(),
            ));
        }

        // Cookie session auth
        let cookie_name = state.config.session_cookie_name();
        let raw_session = extract_cookie(&parts.headers, cookie_name)
            .ok_or_else(|| ApiError::Unauthorized("Sign in required".into()))?;

        // CSRF Origin check on non-GET cookie-authenticated state changes (Invariant 3)
        if parts.method != Method::GET && parts.method != Method::HEAD {
            let origin = parts
                .headers
                .get(header::ORIGIN)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if origin != state.config.public_origin {
                return Err(ApiError::Forbidden(
                    "Origin mismatch on cookie state change".into(),
                ));
            }
        }

        let Some((user, expires)) = state.db.lookup_session(&raw_session)? else {
            return Err(ApiError::Unauthorized("Session expired or invalid".into()));
        };

        Ok(AuthUser {
            user,
            is_bearer: false,
            device_id: None,
            session_expires: Some(expires),
            raw_session: Some(raw_session),
        })
    }
}

#[derive(Debug, Clone)]
pub struct SessionUser(pub AuthUser);

impl FromRequestParts<Arc<AppState>> for SessionUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthUser::from_request_parts(parts, state).await?;
        if auth.is_bearer {
            return Err(ApiError::Forbidden(
                "Browser session required; device tokens are not permitted on this endpoint".into(),
            ));
        }
        Ok(SessionUser(auth))
    }
}

#[derive(Debug, Clone)]
pub struct OperatorUser(pub AuthUser);

impl FromRequestParts<Arc<AppState>> for OperatorUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let SessionUser(auth) = SessionUser::from_request_parts(parts, state).await?;
        if !auth.user.operator {
            return Err(ApiError::Forbidden("Operator role required".into()));
        }
        Ok(OperatorUser(auth))
    }
}

pub fn check_origin_for_public_post(headers: &HeaderMap, state: &AppState) -> ApiResult<()> {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
        && origin != state.config.public_origin
    {
        return Err(ApiError::Forbidden("Invalid Origin header".into()));
    }
    Ok(())
}
