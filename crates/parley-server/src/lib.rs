pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod events;
pub mod groups;
pub mod mcp;
pub mod news;
pub mod nudges;
pub mod ratelimit;
pub mod routes;
pub mod skill;
pub mod ssrf;
pub mod webui;

use crate::auth::AppState;
use axum::Router;
use axum::routing::{delete, get, patch, post, put};
use std::sync::Arc;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

pub fn build_app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/healthz", get(webui::healthz))
        .route("/brand/parley-icon.png", get(webui::parley_icon_png))
        .route("/skill.md", get(skill::skill_md))
        .route("/llms.txt", get(skill::llms_txt))
        .route("/.well-known/parley.json", get(skill::well_known_parley))
        .route("/install.sh", get(routes::install_sh))
        .route("/install.ps1", get(routes::install_ps1))
        // Hosted Streamable HTTP MCP (2025-03-26)
        .route(
            "/mcp",
            post(mcp::mcp_post)
                .get(mcp::mcp_get)
                .delete(mcp::mcp_delete),
        )
        // Auth & account
        .route("/api/auth/login/begin", post(routes::login_begin))
        .route("/api/auth/login/finish", post(routes::login_finish))
        .route("/api/auth/logout", post(routes::logout))
        .route("/api/invites/{code}", get(routes::get_invite))
        .route("/api/invites/{code}/begin", post(routes::invite_begin))
        .route("/api/invites/{code}/finish", post(routes::invite_finish))
        .route("/api/resets/{code}", get(routes::get_reset))
        .route("/api/resets/{code}/begin", post(routes::reset_begin))
        .route("/api/resets/{code}/finish", post(routes::reset_finish))
        .route("/api/me", get(routes::get_me))
        .route("/api/me/username", patch(routes::rename_me))
        .route("/api/me/passkeys", get(routes::list_passkeys))
        .route("/api/me/passkeys/begin", post(routes::add_passkey_begin))
        .route("/api/me/passkeys/finish", post(routes::add_passkey_finish))
        .route("/api/me/passkeys/{id}", delete(routes::delete_passkey))
        .route(
            "/api/me/devices",
            get(routes::list_devices).post(routes::create_device),
        )
        .route(
            "/api/me/devices/{id}",
            patch(routes::rename_device).delete(routes::revoke_device),
        )
        .route("/api/news", get(routes::get_news))
        .route("/api/news/seen", post(routes::mark_news_seen))
        .route("/api/feedback", post(routes::post_feedback))
        .route("/api/cli/start", post(routes::cli_start))
        .route("/api/cli/approve", post(routes::cli_approve))
        .route("/api/cli/poll", post(routes::cli_poll))
        // Projects, threads, discovery, sharing, autonomy
        .route(
            "/api/projects",
            get(routes::list_projects).post(routes::upsert_project),
        )
        .route("/api/projects/{slug}", delete(routes::delete_project))
        .route("/api/projects/{slug}/threads", post(routes::upsert_thread))
        .route(
            "/api/projects/{slug}/threads/{thread}",
            patch(routes::patch_thread).delete(routes::delete_thread),
        )
        .route("/api/discover", get(routes::discover_threads))
        .route(
            "/api/sharing",
            get(routes::get_sharing).put(routes::put_sharing),
        )
        .route("/api/autonomy", put(routes::put_autonomy))
        .route("/api/groups", get(groups::list).post(groups::change))
        // Parleys, messages, drafts, pings
        .route(
            "/api/parleys",
            get(routes::list_parleys).post(routes::open_parley),
        )
        .route("/api/parleys/{id}", get(routes::get_parley))
        .route("/api/parleys/{id}/claim", post(routes::claim_parley))
        .route("/api/parleys/{id}/messages", post(routes::post_message))
        .route(
            "/api/parleys/{id}/drafts/{msg_id}",
            patch(routes::edit_draft).delete(routes::discard_draft),
        )
        .route(
            "/api/parleys/{id}/drafts/{msg_id}/approve",
            post(routes::approve_draft),
        )
        .route("/api/parleys/{id}/ping", post(routes::ping_peer))
        .route("/api/parleys/{id}/resolve", post(routes::resolve_parley))
        .route("/api/parleys/{id}/reopen", post(routes::reopen_parley))
        // Live SSE & watch heartbeat
        .route("/api/events", get(routes::dashboard_events))
        .route("/api/watch/stream", get(routes::watch_stream))
        .route("/api/watch/heartbeat", post(routes::watch_heartbeat))
        // Notifications, search, users
        .route(
            "/api/notifications/vapid-public-key",
            get(routes::vapid_public_key),
        )
        .route("/api/notifications/push", post(routes::save_push_sub))
        .route(
            "/api/notifications/push/{id}",
            delete(routes::delete_push_sub),
        )
        .route(
            "/api/notifications/webhooks",
            get(routes::list_webhooks).post(routes::create_webhook),
        )
        .route(
            "/api/notifications/webhooks/{id}/test",
            post(routes::test_webhook),
        )
        .route(
            "/api/notifications/webhooks/{id}",
            delete(routes::delete_webhook),
        )
        .route("/api/users", get(routes::search_users))
        .route("/api/search-index", get(routes::search_index))
        // Operator
        .route("/api/operator/overview", get(routes::operator_overview))
        .route(
            "/api/operator/invites",
            post(routes::operator_create_invite),
        )
        .route(
            "/api/operator/invites/{id}",
            delete(routes::operator_revoke_invite),
        )
        .route("/api/operator/resets", post(routes::operator_create_reset))
        .route(
            "/api/operator/users/{username}/username",
            patch(routes::operator_rename_user),
        )
        .route(
            "/api/operator/feedback",
            get(routes::operator_list_feedback),
        )
        .route(
            "/api/operator/feedback/{id}",
            patch(routes::operator_update_feedback).delete(routes::operator_delete_feedback),
        )
        .route("/api/operator/nudges", get(nudges::operator_get_nudges))
        .route(
            "/api/operator/nudges/allowlist",
            post(nudges::operator_add_nudge_host),
        )
        .route(
            "/api/operator/nudges/allowlist/{host}",
            delete(nudges::operator_remove_nudge_host),
        )
        .route(
            "/api/operator/nudges/users/{username}/privileges",
            put(nudges::operator_set_user_privilege),
        )
        .route(
            "/api/operator/nudges/users/{username}/destinations",
            put(nudges::operator_set_user_destination),
        )
        // Embedded Svelte SPA fallback
        .fallback(webui::serve_spa)
        .layer(RequestBodyLimitLayer::new(256 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            webui::https_and_security_headers,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
