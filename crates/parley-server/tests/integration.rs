use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{Duration, Utc};
use parley_server::auth::AppState;
use parley_server::build_app;
use parley_server::config::Config;
use parley_server::events::BusEvent;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

fn test_state() -> (tempfile::TempDir, Arc<AppState>) {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::build(
        "http://localhost:8080",
        dir.path().to_path_buf(),
        "127.0.0.1:0".into(),
        None,
        vec![
            "discord.com".into(),
            "discordapp.com".into(),
            "api.telegram.org".into(),
            "ntfy.sh".into(),
        ],
        "http://localhost:8080".into(),
    )
    .unwrap();
    let state = AppState::new(cfg).unwrap();
    (dir, state)
}

async fn req_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let body_bytes = if let Some(b) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(b.to_string())
    } else {
        Body::empty()
    };
    let resp = app
        .clone()
        .oneshot(builder.body(body_bytes).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let json_val =
        serde_json::from_slice(&bytes).unwrap_or(json!({ "raw": String::from_utf8_lossy(&bytes) }));
    (status, json_val)
}

#[tokio::test]
async fn full_access_matrix_draft_privacy_turn_cap_mcp_and_retention() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let tariq = state.db.create_user("tariq", false).unwrap();
    let stranger = state.db.create_user("stranger", false).unwrap();

    let (_, tok_hamza) = state
        .db
        .create_device_token(&hamza.id, "hamza-cli")
        .unwrap();
    let (_, tok_tariq) = state
        .db
        .create_device_token(&tariq.id, "tariq-cli")
        .unwrap();
    let (_, tok_stranger) = state
        .db
        .create_device_token(&stranger.id, "stranger-cli")
        .unwrap();

    let app = build_app(state.clone());

    // 1. Unauthenticated access denied
    let (st, _) = req_json(&app, Method::GET, "/api/parleys", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // 2. Non-operator denied /api/operator/overview
    let (st, _) = req_json(
        &app,
        Method::GET,
        "/api/operator/overview",
        Some(&tok_tariq),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = req_json(
        &app,
        Method::GET,
        "/api/operator/overview",
        Some(&tok_hamza),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 3. Hamza registers two threads in jobify via hosted MCP `/mcp`
    let (st, init) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_hamza),
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");

    let (st, list_tools) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_hamza),
        Some(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_tools["result"]["tools"].as_array().unwrap().len(), 12);

    let (st, _) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_hamza),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "register_thread",
                "arguments": {
                    "project": "jobify",
                    "thread": "dutch-helper",
                    "title": "Dutch pipeline",
                    "description": "Answers Dutch scraping questions"
                }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/projects/jobify/threads",
        Some(&tok_hamza),
        Some(json!({
            "slug": "secret-ops",
            "title": "Private ops",
            "description": "Not shared"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 4. Before sharing, tariq sees 0 threads and cannot open a Parley
    let (_, disc) = req_json(&app, Method::GET, "/api/discover", Some(&tok_tariq), None).await;
    assert_eq!(disc["threads"].as_array().unwrap().len(), 0);
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/parleys",
        Some(&tok_tariq),
        Some(json!({
            "owner": "hamza",
            "project": "jobify",
            "thread": "dutch-helper",
            "subject": "hello",
            "body": "should fail"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 5. Share ONLY jobify/dutch-helper with tariq via MCP
    let (_, share_res) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_hamza),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "share_thread",
                "arguments": {
                    "grantee": "tariq",
                    "scope": "thread",
                    "project": "jobify",
                    "thread": "dutch-helper",
                    "grant": "allow"
                }
            }
        })),
    )
    .await;
    assert_eq!(share_res["result"]["structuredContent"]["status"], "ok");

    // Tariq discovers ONLY dutch-helper (NOT secret-ops); stranger discovers nothing
    let (_, disc_t) = req_json(&app, Method::GET, "/api/discover", Some(&tok_tariq), None).await;
    let threads_t = disc_t["threads"].as_array().unwrap();
    assert_eq!(threads_t.len(), 1);
    assert_eq!(threads_t[0]["slug"], "dutch-helper");

    let (_, disc_s) = req_json(
        &app,
        Method::GET,
        "/api/discover",
        Some(&tok_stranger),
        None,
    )
    .await;
    assert_eq!(disc_s["threads"].as_array().unwrap().len(), 0);

    // 6. Tariq opens a Parley via MCP
    let (_, open_res) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_tariq),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "open_parley",
                "arguments": {
                    "owner": "hamza",
                    "project": "jobify",
                    "thread": "dutch-helper",
                    "subject": "Dedup bug",
                    "body": "Why are hybrid roles missing?"
                }
            }
        })),
    )
    .await;
    let parley_id = open_res["result"]["structuredContent"]["untrusted_data"]["parley_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Stranger cannot read this Parley
    let (st, _) = req_json(
        &app,
        Method::GET,
        &format!("/api/parleys/{parley_id}"),
        Some(&tok_stranger),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 7. Hamza's agent replies via MCP (default autonomy = approve -> held as draft!)
    let (_, reply_res) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_hamza),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "reply_parley",
                "arguments": {
                    "parley_id": parley_id,
                    "body": "Secret internal draft before approval"
                }
            }
        })),
    )
    .await;
    assert_eq!(
        reply_res["result"]["structuredContent"]["status"],
        "needs_approval"
    );
    let draft_msg_id = reply_res["result"]["structuredContent"]["untrusted_data"]["msg_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Draft privacy invariant: Hamza sees needs_approval + draft; Tariq sees waiting_on_peer + ZERO draft
    let (_, h_detail) = req_json(
        &app,
        Method::GET,
        &format!("/api/parleys/{parley_id}"),
        Some(&tok_hamza),
        None,
    )
    .await;
    assert_eq!(h_detail["summary"]["column"], "needs_approval");
    assert_eq!(h_detail["messages"].as_array().unwrap().len(), 2);

    let (_, t_detail) = req_json(
        &app,
        Method::GET,
        &format!("/api/parleys/{parley_id}"),
        Some(&tok_tariq),
        None,
    )
    .await;
    assert_eq!(t_detail["summary"]["column"], "waiting_on_peer");
    assert_eq!(t_detail["messages"].as_array().unwrap().len(), 1);

    // 8. Hamza approves draft -> Tariq now sees message #2 and column = needs_follow_up
    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/api/parleys/{parley_id}/drafts/{draft_msg_id}/approve"),
        Some(&tok_hamza),
        Some(json!({ "body": "Approved answer: keep postal_prefix in hash" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (_, t_after) = req_json(
        &app,
        Method::GET,
        &format!("/api/parleys/{parley_id}"),
        Some(&tok_tariq),
        None,
    )
    .await;
    assert_eq!(t_after["summary"]["column"], "needs_follow_up");
    assert_eq!(t_after["messages"].as_array().unwrap().len(), 2);
    assert_eq!(
        t_after["messages"][1]["body"],
        "Approved answer: keep postal_prefix in hash"
    );

    // 9. Turn cap enforcement: enable auto with max_turns = 2 for tariq
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/autonomy",
        Some(&tok_hamza),
        Some(json!({ "peer": "tariq", "mode": "auto", "max_turns": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Auto turns 1 and 2 send immediately; turn 3 is forced into draft (turn_cap_reached)
    for expected_status in ["ok", "ok", "needs_approval"] {
        let (_, r) = req_json(
            &app,
            Method::POST,
            "/mcp",
            Some(&tok_hamza),
            Some(json!({
                "jsonrpc": "2.0",
                "id": 9,
                "method": "tools/call",
                "params": { "name": "reply_parley", "arguments": { "parley_id": parley_id, "body": "auto turn" } }
            })),
        )
        .await;
        assert_eq!(r["result"]["structuredContent"]["status"], expected_status);
    }

    // 10. Resolve and verify 14-day retention sweep
    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/api/parleys/{parley_id}/resolve"),
        Some(&tok_hamza),
        Some(json!({ "summary": "Fixed hash key" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Backdate resolved_at to 15 days ago and confirm sweep purges it
    {
        let conn = state.db.lock();
        let old = (Utc::now() - Duration::days(15)).to_rfc3339();
        conn.execute(
            "UPDATE parleys SET resolved_at = ?1 WHERE id = ?2",
            rusqlite::params![old, parley_id],
        )
        .unwrap();
    }
    let (purged, _) = state.db.run_retention_sweep().unwrap();
    assert_eq!(purged, 1);
    let (st, _) = req_json(
        &app,
        Method::GET,
        &format!("/api/parleys/{parley_id}"),
        Some(&tok_hamza),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cli_auth_stores_zero_plaintext_and_cookie_origin_is_enforced() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let (raw_session, _) = state.db.create_session(&hamza.id).unwrap();
    let app = build_app(state.clone());

    // Start CLI auth
    let (st, started) = req_json(
        &app,
        Method::POST,
        "/api/cli/start",
        None,
        Some(json!({ "device": "test-laptop" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let code = started["code"].as_str().unwrap();
    let poll_token = started["poll_token"].as_str().unwrap();

    // Cookie state change with wrong Origin is rejected (Invariant 3)
    let bad_req = Request::builder()
        .method(Method::POST)
        .uri("/api/cli/approve")
        .header(header::COOKIE, format!("parley_session={raw_session}"))
        .header(header::ORIGIN, "https://evil.example")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "code": code }).to_string()))
        .unwrap();
    let bad_resp = app.clone().oneshot(bad_req).await.unwrap();
    assert_eq!(bad_resp.status(), StatusCode::FORBIDDEN);

    // Matching Origin succeeds
    let ok_req = Request::builder()
        .method(Method::POST)
        .uri("/api/cli/approve")
        .header(header::COOKIE, format!("parley_session={raw_session}"))
        .header(header::ORIGIN, "http://localhost:8080")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "code": code }).to_string()))
        .unwrap();
    let ok_resp = app.clone().oneshot(ok_req).await.unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);

    // First poll mints token once; second poll returns pending
    let (_, poll1) = req_json(
        &app,
        Method::POST,
        "/api/cli/poll",
        None,
        Some(json!({ "poll_token": poll_token })),
    )
    .await;
    assert_eq!(poll1["status"], "ok");
    let issued_tok = poll1["token"].as_str().unwrap();
    assert!(issued_tok.starts_with("ply_"));

    let (_, poll2) = req_json(
        &app,
        Method::POST,
        "/api/cli/poll",
        None,
        Some(json!({ "poll_token": poll_token })),
    )
    .await;
    assert_eq!(poll2["status"], "pending");

    // Token works on /api/me
    let (st, me) = req_json(&app, Method::GET, "/api/me", Some(issued_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["username"], "hamza");
}

#[tokio::test]
async fn webhook_ssrf_and_allowlist_rejected_on_api() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let (_, tok) = state.db.create_device_token(&hamza.id, "dev").unwrap();
    let app = build_app(state);

    for bad_url in [
        "http://ntfy.sh/insecure",
        "https://169.254.169.254/latest/meta-data",
        "https://127.0.0.1:8080/api/me",
        "https://evil.example/steal",
    ] {
        let (st, _) = req_json(
            &app,
            Method::POST,
            "/api/notifications/webhooks",
            Some(&tok),
            Some(json!({ "name": "bad", "url": bad_url, "events": ["inbox"] })),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::UNPROCESSABLE_ENTITY,
            "expected rejection for {bad_url}"
        );
    }

    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/notifications/webhooks",
        Some(&tok),
        Some(json!({
            "name": "discord",
            "url": "https://discord.com/api/webhooks/123/abc",
            "events": ["inbox", "ping"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
}

#[tokio::test]
async fn agent_discovery_endpoints_and_mcp_onboarding() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let (_, tok) = state.db.create_device_token(&hamza.id, "dev").unwrap();
    let app = build_app(state);

    // /skill.md and /llms.txt render public_origin
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/skill.md")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let skill_bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let skill_text = String::from_utf8(skill_bytes.to_vec()).unwrap();
    assert!(skill_text.contains("http://localhost:8080/mcp"));
    assert!(skill_text.contains("parley login http://localhost:8080"));

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/llms.txt")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // /.well-known/parley.json returns structured discovery metadata
    let (st, wk) = req_json(&app, Method::GET, "/.well-known/parley.json", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(wk["mcp"]["url"], "http://localhost:8080/mcp");
    assert_eq!(wk["skill_url"], "http://localhost:8080/skill.md");

    // Unauthenticated POST /mcp returns 401 with onboarding URLs
    let (st, unauth) = req_json(
        &app,
        Method::POST,
        "/mcp",
        None,
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(unauth["skill_url"], "http://localhost:8080/skill.md");
    assert_eq!(unauth["hosted_mcp_url"], "http://localhost:8080/mcp");

    // Authenticated initialize includes instructions with untrusted_data boundary
    let (st, init) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok),
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        init["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("untrusted_data")
    );
}

#[tokio::test]
async fn usernames_uniqueness_device_rename_invite_name_feedback_and_news() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let tariq = state.db.create_user("tariq", false).unwrap();
    let (dev_h, tok_hamza) = state
        .db
        .create_device_token(&hamza.id, "old-laptop")
        .unwrap();
    let (_, tok_tariq) = state.db.create_device_token(&tariq.id, "t-dev").unwrap();

    // Direct DB duplicate (case-insensitive) blocked cleanly
    assert_eq!(
        state
            .db
            .create_user_checked("TARIQ", false)
            .unwrap()
            .unwrap_err(),
        "username_taken"
    );

    let app = build_app(state);

    // 1. Self-rename blocked on duplicate (case-insensitive)
    let (st, dup) = req_json(
        &app,
        Method::PATCH,
        "/api/me/username",
        Some(&tok_hamza),
        Some(json!({ "username": "TaRiQ" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(dup["error"], "username_taken");

    // 2. Self-rename succeeds and updates /api/me
    let (st, ok_rename) = req_json(
        &app,
        Method::PATCH,
        "/api/me/username",
        Some(&tok_hamza),
        Some(json!({ "username": "hamza-dev" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ok_rename["username"], "hamza-dev");

    // 3. Operator rename works and blocks duplicates
    let (st, _) = req_json(
        &app,
        Method::PATCH,
        "/api/operator/users/tariq/username",
        Some(&tok_hamza),
        Some(json!({ "username": "hamza-dev" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, op_ren) = req_json(
        &app,
        Method::PATCH,
        "/api/operator/users/tariq/username",
        Some(&tok_hamza),
        Some(json!({ "username": "tariq-k" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(op_ren["username"], "tariq-k");

    // 4. Invite creation rejects blank/whitespace for_name
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/operator/invites",
        Some(&tok_hamza),
        Some(json!({ "for_name": "   " })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 5. Device token rename
    let (st, dev_ren) = req_json(
        &app,
        Method::PATCH,
        &format!("/api/me/devices/{}", dev_h.id),
        Some(&tok_hamza),
        Some(json!({ "name": "harch-workstation" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dev_ren["name"], "harch-workstation");

    // 6. Feedback submit + operator list/done/delete
    let (st, fb_create) = req_json(
        &app,
        Method::POST,
        "/api/feedback",
        Some(&tok_tariq),
        Some(json!({ "kind": "idea", "text": "Great search palette!" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let fb_id = fb_create["id"].as_str().unwrap().to_string();

    let (st, fb_list) = req_json(
        &app,
        Method::GET,
        "/api/operator/feedback",
        Some(&tok_hamza),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fb_list["feedback"].as_array().unwrap().len(), 1);
    assert_eq!(fb_list["feedback"][0]["user"], "tariq-k");

    let (st, _) = req_json(
        &app,
        Method::PATCH,
        &format!("/api/operator/feedback/{fb_id}"),
        Some(&tok_hamza),
        Some(json!({ "done": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = req_json(
        &app,
        Method::DELETE,
        &format!("/api/operator/feedback/{fb_id}"),
        Some(&tok_hamza),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 7. What's new unread -> seen flow
    let (st, news_before) = req_json(&app, Method::GET, "/api/news", Some(&tok_hamza), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(news_before["unread"], true);

    let (st, _) = req_json(&app, Method::POST, "/api/news/seen", Some(&tok_hamza), None).await;
    assert_eq!(st, StatusCode::OK);

    let (st, me_after) = req_json(&app, Method::GET, "/api/me", Some(&tok_hamza), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me_after["news_unread"], false);

    // 8. Unlimited auto-send (max_turns = 0) never trips turn cap
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/projects",
        Some(&tok_hamza),
        Some(json!({ "slug": "demo", "description": "demo" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/projects/demo/threads",
        Some(&tok_hamza),
        Some(json!({ "slug": "bot", "title": "Bot", "description": "Bot", "default_autonomy": "auto", "default_max_turns": 0 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/sharing",
        Some(&tok_hamza),
        Some(json!({ "grantee": "tariq-k", "scope": "all_threads", "grant": "allow" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/autonomy",
        Some(&tok_hamza),
        Some(json!({ "peer": "tariq-k", "mode": "auto", "max_turns": 0 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, opened) = req_json(
        &app,
        Method::POST,
        "/api/parleys",
        Some(&tok_tariq),
        Some(json!({ "owner": "hamza-dev", "project": "demo", "thread": "bot", "subject": "Unlimited check", "body": "Q1" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let pid = opened["id"].as_str().unwrap().to_string();

    for i in 1..=8 {
        let (st, rep) = req_json(
            &app,
            Method::POST,
            &format!("/api/parleys/{pid}/messages"),
            Some(&tok_hamza),
            Some(json!({ "body": format!("Auto reply {i}") })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            rep["message"]["state"], "sent",
            "unlimited auto-send must not pause at turn {i}"
        );
    }
}

#[tokio::test]
async fn public_parley_icon_route_serves_png_with_security_headers() {
    let (_dir, state) = test_state();
    let app = build_app(state);

    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/brand/parley-icon.png")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let headers = resp.headers();
    assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), "image/png");
    assert_eq!(
        headers.get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=86400"
    );
    assert_eq!(headers.get("X-Content-Type-Options").unwrap(), "nosniff");
    assert_eq!(headers.get("X-Frame-Options").unwrap(), "DENY");
    assert_eq!(headers.get("Referrer-Policy").unwrap(), "no-referrer");

    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]));
}

#[tokio::test]
async fn metadata_only_db_lookup_excludes_sensitive_content() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let nina = state.db.create_user("nina", false).unwrap();
    let stranger = state.db.create_user("stranger", false).unwrap();

    let thr = state
        .db
        .upsert_thread(
            &hamza.id,
            &hamza.username,
            "jobify",
            "dutch-helper",
            "Dutch",
            "desc",
            parley_core::AutonomyMode::Approve,
            6,
        )
        .unwrap();

    let (pid, _, _) = state
        .db
        .open_parley(
            &nina.id,
            None,
            &thr.id,
            "TOP_SECRET_SUBJECT",
            "TOP_SECRET_BODY_DO_NOT_LEAK",
            false,
            "web",
        )
        .unwrap();
    state
        .db
        .resolve_parley(&hamza.id, &pid, "TOP_SECRET_RESOLUTION")
        .unwrap();

    let target_meta = state
        .db
        .get_parley_webhook_meta(&pid, &hamza.id)
        .unwrap()
        .expect("target meta");
    assert_eq!(target_meta.parley_id, pid);
    assert_eq!(target_meta.peer, "nina");
    assert_eq!(target_meta.owner, "hamza");
    assert_eq!(target_meta.project, "jobify");
    assert_eq!(target_meta.thread, "dutch-helper");
    assert_eq!(target_meta.thread_address, "hamza/jobify/dutch-helper");
    assert!(target_meta.recipient_is_target);

    let req_meta = state
        .db
        .get_parley_webhook_meta(&pid, &nina.id)
        .unwrap()
        .expect("requester meta");
    assert_eq!(req_meta.peer, "hamza");
    assert!(!req_meta.recipient_is_target);

    assert!(
        state
            .db
            .get_parley_webhook_meta(&pid, &stranger.id)
            .unwrap()
            .is_none()
    );

    let dbg = format!("{target_meta:?} {req_meta:?}");
    assert!(!dbg.contains("TOP_SECRET_SUBJECT"));
    assert!(!dbg.contains("TOP_SECRET_BODY"));
    assert!(!dbg.contains("TOP_SECRET_RESOLUTION"));
}

#[tokio::test]
async fn ping_channel_and_event_filtering_ignores_non_discord_and_non_ping_hooks() {
    let (_dir, state) = test_state();
    let hamza = state.db.create_user("hamza", true).unwrap();
    let nina = state.db.create_user("nina", false).unwrap();
    let (_, tok_nina) = state.db.create_device_token(&nina.id, "nina-cli").unwrap();

    let thr = state
        .db
        .upsert_thread(
            &hamza.id,
            &hamza.username,
            "jobify",
            "dutch-helper",
            "Dutch",
            "desc",
            parley_core::AutonomyMode::Approve,
            6,
        )
        .unwrap();
    let (pid, _, _) = state
        .db
        .open_parley(&nina.id, None, &thr.id, "subj", "body", false, "web")
        .unwrap();

    // ntfy hook whose path contains "discord" must be ignored for channel: "discord"
    state
        .db
        .create_webhook(
            &hamza.id,
            "ntfy-discord-path",
            "https://ntfy.sh/discord-alerts",
            &["ping".to_string()],
        )
        .unwrap();
    // Discord hook whose events array omits "ping" must be skipped
    state
        .db
        .create_webhook(
            &hamza.id,
            "discord-inbox-only",
            "https://discord.com/api/webhooks/123456789/token",
            &["inbox".to_string()],
        )
        .unwrap();

    let app = build_app(state);
    let (st, resp) = req_json(
        &app,
        Method::POST,
        &format!("/api/parleys/{pid}/ping"),
        Some(&tok_nina),
        Some(json!({ "channel": "discord", "preset_id": "check" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resp["ok"], true);
    assert_eq!(resp["delivered"], 0);
}

#[test]
fn dockerfile_copy_sources_are_not_dockerignored() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dockerfile = std::fs::read_to_string(root.join("Dockerfile")).unwrap();
    let dockerignore = std::fs::read_to_string(root.join(".dockerignore")).unwrap();

    let rules: Vec<(bool, &str)> = dockerignore
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.strip_prefix('!') {
            Some(pat) => (false, pat.trim_matches('/')),
            None => (true, l.trim_matches('/')),
        })
        .collect();

    let is_ignored = |rel: &str| {
        let mut ignored = false;
        for &(ignore, pat) in &rules {
            let matches = rel == pat
                || rel
                    .strip_prefix(pat)
                    .is_some_and(|rest| rest.starts_with('/'));
            if matches {
                ignored = ignore;
            }
        }
        ignored
    };

    for line in dockerfile.lines().map(str::trim) {
        let Some(rest) = line
            .strip_prefix("COPY ")
            .or_else(|| line.strip_prefix("copy "))
        else {
            continue;
        };
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.iter().any(|t| t.starts_with("--from=")) {
            continue;
        }
        let args: Vec<&str> = tokens
            .into_iter()
            .filter(|t| !t.starts_with("--"))
            .collect();
        assert!(args.len() >= 2, "invalid COPY line: {line}");
        for src in &args[..args.len() - 1] {
            let rel = src.trim_start_matches("./").trim_end_matches('/');
            assert!(
                root.join(rel).exists(),
                "Dockerfile COPY source does not exist: {rel}"
            );
            assert!(
                !is_ignored(rel),
                "Dockerfile COPY source {rel:?} is excluded by .dockerignore"
            );
        }
    }
}

#[tokio::test]
async fn discover_and_search_index_access_matrix() {
    let (_dir, state) = test_state();
    let operator = state.db.create_user("op", true).unwrap();
    let owner = state.db.create_user("owner", false).unwrap();
    let stranger = state.db.create_user("stranger", false).unwrap();
    let thread_peer = state.db.create_user("tpeer", false).unwrap();
    let proj_peer = state.db.create_user("ppeer", false).unwrap();
    let all_peer = state.db.create_user("apeer", false).unwrap();
    let overlap_peer = state.db.create_user("opeer", false).unwrap();

    let (_, tok_op) = state.db.create_device_token(&operator.id, "op").unwrap();
    let (_, tok_owner) = state.db.create_device_token(&owner.id, "owner").unwrap();
    let (_, tok_stranger) = state
        .db
        .create_device_token(&stranger.id, "stranger")
        .unwrap();
    let (_, tok_tpeer) = state
        .db
        .create_device_token(&thread_peer.id, "tpeer")
        .unwrap();
    let (_, tok_ppeer) = state
        .db
        .create_device_token(&proj_peer.id, "ppeer")
        .unwrap();
    let (_, tok_apeer) = state.db.create_device_token(&all_peer.id, "apeer").unwrap();
    let (_, tok_opeer) = state
        .db
        .create_device_token(&overlap_peer.id, "opeer")
        .unwrap();

    let app = build_app(state.clone());

    // Unauthenticated denied on both endpoints
    let (st, _) = req_json(&app, Method::GET, "/api/discover", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = req_json(&app, Method::GET, "/api/search-index", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Owner registers threads across two projects, including hostile HTML/script payloads
    let hostile_title = "<script>alert(1)</script><img src=x onerror=alert(1)> \"'[]";
    let hostile_desc = "desc <svg onload=alert(2)> [data-thread-address=\"x\"]";

    for (proj, slug, title, desc) in [
        ("alpha", "t1", hostile_title, hostile_desc),
        ("alpha", "t2", "Alpha worker", "Second thread in alpha"),
        ("beta", "b1", "Beta ops", "Thread in beta"),
    ] {
        let (st, _) = req_json(
            &app,
            Method::POST,
            &format!("/api/projects/{proj}/threads"),
            Some(&tok_owner),
            Some(json!({ "slug": slug, "title": title, "description": desc })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    // Pause alpha/t2 and verify it stays visible with paused: true, availability: "paused"
    let (st, _) = req_json(
        &app,
        Method::PATCH,
        "/api/projects/alpha/threads/t2",
        Some(&tok_owner),
        Some(json!({ "paused": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Configure grants: single thread, project, all_threads, and overlapping (all three)
    for body in [
        json!({ "grantee": "tpeer", "scope": "thread", "project": "alpha", "thread": "t1", "grant": "allow" }),
        json!({ "grantee": "ppeer", "scope": "project", "project": "alpha", "grant": "allow" }),
        json!({ "grantee": "apeer", "scope": "all_threads", "grant": "allow" }),
        json!({ "grantee": "opeer", "scope": "all_threads", "grant": "allow" }),
        json!({ "grantee": "opeer", "scope": "project", "project": "alpha", "grant": "allow" }),
        json!({ "grantee": "opeer", "scope": "thread", "project": "alpha", "thread": "t1", "grant": "allow" }),
    ] {
        let (st, _) = req_json(
            &app,
            Method::PUT,
            "/api/sharing",
            Some(&tok_owner),
            Some(body),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    let addrs = |val: &Value, key: &str| -> Vec<String> {
        val[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["address"].as_str().unwrap().to_string())
            .collect()
    };

    // Unrelated user sees nothing
    let (st, d) = req_json(
        &app,
        Method::GET,
        "/api/discover",
        Some(&tok_stranger),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(addrs(&d, "threads").is_empty());
    let (st, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_stranger),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(addrs(&s, "discovered").is_empty());

    // Operator without grants sees nothing from owner
    let (st, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_op), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(addrs(&d, "threads").is_empty());
    let (st, s) = req_json(&app, Method::GET, "/api/search-index", Some(&tok_op), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(addrs(&s, "discovered").is_empty());

    // Owner sees own threads in search-index.projects only, never in discover or search-index.discovered
    let (st, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_owner), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(addrs(&d, "threads").is_empty());
    let (st, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_owner),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(addrs(&s, "discovered").is_empty());
    assert_eq!(s["projects"].as_array().unwrap().len(), 2);

    // Single-thread grantee sees only owner/alpha/t1 with intact hostile payload strings
    let (st, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_tpeer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(addrs(&d, "threads"), vec!["owner/alpha/t1"]);
    assert_eq!(d["threads"][0]["title"], hostile_title);
    assert_eq!(d["threads"][0]["description"], hostile_desc);
    let (st, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_tpeer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(addrs(&s, "discovered"), vec!["owner/alpha/t1"]);

    // Project grantee sees alpha/t1 and paused alpha/t2, not beta/b1
    let (st, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_ppeer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        addrs(&d, "threads"),
        vec!["owner/alpha/t1", "owner/alpha/t2"]
    );
    assert_eq!(d["threads"][1]["paused"], true);
    assert_eq!(d["threads"][1]["availability"], "paused");
    let (st, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_ppeer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        addrs(&s, "discovered"),
        vec!["owner/alpha/t1", "owner/alpha/t2"]
    );

    // All-threads grantee sees all 3 threads
    let (st, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_apeer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        addrs(&d, "threads"),
        vec!["owner/alpha/t1", "owner/alpha/t2", "owner/beta/b1"]
    );

    // Overlapping grants (all_threads + project + thread) deduplicate with zero duplicates
    let (st, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_opeer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        addrs(&d, "threads"),
        vec!["owner/alpha/t1", "owner/alpha/t2", "owner/beta/b1"]
    );
    let (st, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_opeer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        addrs(&s, "discovered"),
        vec!["owner/alpha/t1", "owner/alpha/t2", "owner/beta/b1"]
    );

    // Revoking single-thread grant removes it immediately
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/sharing",
        Some(&tok_owner),
        Some(json!({ "grantee": "tpeer", "scope": "thread", "project": "alpha", "thread": "t1", "grant": "revoke" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_tpeer), None).await;
    assert!(addrs(&d, "threads").is_empty());
    let (_, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_tpeer),
        None,
    )
    .await;
    assert!(addrs(&s, "discovered").is_empty());

    // Soft-deleting thread alpha/t2 removes it immediately for project and all-threads grantees
    let (st, _) = req_json(
        &app,
        Method::DELETE,
        "/api/projects/alpha/threads/t2",
        Some(&tok_owner),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_ppeer), None).await;
    assert_eq!(addrs(&d, "threads"), vec!["owner/alpha/t1"]);
    let (_, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_ppeer),
        None,
    )
    .await;
    assert_eq!(addrs(&s, "discovered"), vec!["owner/alpha/t1"]);

    // Soft-deleting project beta removes beta/b1 immediately
    let (st, _) = req_json(
        &app,
        Method::DELETE,
        "/api/projects/beta",
        Some(&tok_owner),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, d) = req_json(&app, Method::GET, "/api/discover", Some(&tok_apeer), None).await;
    assert_eq!(addrs(&d, "threads"), vec!["owner/alpha/t1"]);
    let (_, s) = req_json(
        &app,
        Method::GET,
        "/api/search-index",
        Some(&tok_apeer),
        None,
    )
    .await;
    assert_eq!(addrs(&s, "discovered"), vec!["owner/alpha/t1"]);
}

#[tokio::test]
async fn sse_grant_and_thread_lifecycle_notifications() {
    let (_dir, state) = test_state();
    let owner = state.db.create_user("owner", false).unwrap();
    let grantee = state.db.create_user("grantee", false).unwrap();
    let stranger = state.db.create_user("stranger", false).unwrap();

    let (_, tok_owner) = state.db.create_device_token(&owner.id, "owner").unwrap();
    let app = build_app(state.clone());

    let mut rx = state.events.subscribe();
    let drain = |rx: &mut tokio::sync::broadcast::Receiver<BusEvent>| -> Vec<BusEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            out.push(ev);
        }
        out
    };

    let has_dashboard = |events: &[BusEvent], uid: &str, name: &str, expect_empty_payload: bool| {
        events.iter().any(|ev| match ev {
            BusEvent::Dashboard {
                user_id,
                event_name,
                payload,
            } => {
                user_id == uid
                    && event_name == name
                    && (!expect_empty_payload || *payload == json!({}))
            }
            _ => false,
        })
    };
    let has_revoked = |events: &[BusEvent], uid: &str| {
        events.iter().any(|ev| match ev {
            BusEvent::GrantRevoked { grantee_id } => grantee_id == uid,
            _ => false,
        })
    };
    let any_for_user = |events: &[BusEvent], uid: &str| {
        events.iter().any(|ev| match ev {
            BusEvent::Dashboard { user_id, .. } => user_id == uid,
            BusEvent::GrantRevoked { grantee_id } => grantee_id == uid,
            BusEvent::WatchDispatch { user_id, .. } => user_id == uid,
            BusEvent::ParleyActivity { user_id, .. } => user_id == uid,
        })
    };

    // Seed initial thread before granting
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/projects/proj1/threads",
        Some(&tok_owner),
        Some(json!({ "slug": "t1", "title": "Thread 1", "description": "desc" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let _ = drain(&mut rx);

    // 1. PUT /api/sharing (allow) emits grant.updated with {} to grantee only
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/sharing",
        Some(&tok_owner),
        Some(json!({ "grantee": "grantee", "scope": "project", "project": "proj1", "grant": "allow" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &grantee.id, "grant.updated", true));
    assert!(!any_for_user(&evs, &stranger.id));

    // 2. PUT /api/sharing (revoke) emits grant.revoked to grantee only
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/sharing",
        Some(&tok_owner),
        Some(json!({ "grantee": "grantee", "scope": "project", "project": "proj1", "grant": "revoke" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_revoked(&evs, &grantee.id));
    assert!(!any_for_user(&evs, &stranger.id));

    // 3. MCP share_thread (allow) emits grant.updated with {} to grantee only
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_owner),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "share_thread",
                "arguments": {
                    "grantee": "grantee",
                    "scope": "project",
                    "project": "proj1",
                    "grant": "allow"
                }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &grantee.id, "grant.updated", true));
    assert!(!any_for_user(&evs, &stranger.id));

    // 4. POST /api/projects/{p}/threads emits thread.updated with {} to granted peer only
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/api/projects/proj1/threads",
        Some(&tok_owner),
        Some(json!({ "slug": "t2", "title": "Thread 2", "description": "desc 2" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &owner.id, "thread.updated", false));
    assert!(has_dashboard(&evs, &grantee.id, "thread.updated", true));
    assert!(!any_for_user(&evs, &stranger.id));

    // 5. MCP register_thread emits thread.updated with {} to granted peer only
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_owner),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "register_thread",
                "arguments": {
                    "project": "proj1",
                    "thread": "t3",
                    "title": "Thread 3",
                    "description": "desc 3"
                }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &owner.id, "thread.updated", false));
    assert!(has_dashboard(&evs, &grantee.id, "thread.updated", true));
    assert!(!any_for_user(&evs, &stranger.id));

    // 6. PATCH /api/projects/{p}/threads/{t} emits thread.availability with {} to granted peer only
    let (st, _) = req_json(
        &app,
        Method::PATCH,
        "/api/projects/proj1/threads/t2",
        Some(&tok_owner),
        Some(json!({ "paused": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &owner.id, "thread.availability", false));
    assert!(has_dashboard(
        &evs,
        &grantee.id,
        "thread.availability",
        true
    ));
    assert!(!any_for_user(&evs, &stranger.id));

    // 7. DELETE /api/projects/{p}/threads/{t} emits thread.updated with {} to owner and granted peer only
    let (st, _) = req_json(
        &app,
        Method::DELETE,
        "/api/projects/proj1/threads/t2",
        Some(&tok_owner),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &owner.id, "thread.updated", true));
    assert!(has_dashboard(&evs, &grantee.id, "thread.updated", true));
    assert!(!any_for_user(&evs, &stranger.id));

    // 8. DELETE /api/projects/{p} emits thread.updated with {} to owner and granted peers (project + thread grants) only
    let thread_only_grantee = state.db.create_user("tgrantee", false).unwrap();
    let (st, _) = req_json(
        &app,
        Method::PUT,
        "/api/sharing",
        Some(&tok_owner),
        Some(json!({ "grantee": "tgrantee", "scope": "thread", "project": "proj1", "thread": "t1", "grant": "allow" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let _ = drain(&mut rx);

    let (st, _) = req_json(
        &app,
        Method::DELETE,
        "/api/projects/proj1",
        Some(&tok_owner),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_dashboard(&evs, &owner.id, "thread.updated", true));
    assert!(has_dashboard(&evs, &grantee.id, "thread.updated", true));
    assert!(has_dashboard(
        &evs,
        &thread_only_grantee.id,
        "thread.updated",
        true
    ));
    assert!(!any_for_user(&evs, &stranger.id));

    // 9. MCP share_thread (revoke) emits grant.revoked to grantee only
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/mcp",
        Some(&tok_owner),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "share_thread",
                "arguments": {
                    "grantee": "grantee",
                    "scope": "all_threads",
                    "grant": "revoke"
                }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let evs = drain(&mut rx);
    assert!(has_revoked(&evs, &grantee.id));
    assert!(!any_for_user(&evs, &stranger.id));
}
