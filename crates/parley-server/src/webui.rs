use crate::auth::AppState;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;
use std::sync::Arc;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

const PARLEY_ICON_PNG: &[u8] = include_bytes!("../../../brand/parley-icon-512.png");
const PERMISSIONS_POLICY: &str = "camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=(), hid=(), bluetooth=(), display-capture=()";

fn is_forwarded_http(headers: &HeaderMap) -> bool {
    if let Some(proto) = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        && proto
            .split(',')
            .next()
            .is_some_and(|first| first.trim().eq_ignore_ascii_case("http"))
    {
        return true;
    }
    if let Some(cf_visitor) = headers.get("cf-visitor").and_then(|v| v.to_str().ok())
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(cf_visitor)
        && val
            .get("scheme")
            .and_then(|s| s.as_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("http"))
    {
        return true;
    }
    false
}

fn safe_redirect_path_and_query(uri: &Uri) -> &str {
    match uri.path_and_query().map(|pq| pq.as_str()) {
        Some(pq) if pq.starts_with('/') && !pq.starts_with("//") => pq,
        _ => "/",
    }
}

pub async fn https_and_security_headers(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    if !state.config.is_localhost
        && req.uri().path() != "/healthz"
        && is_forwarded_http(req.headers())
    {
        let target = format!(
            "{}{}",
            state.config.public_origin,
            safe_redirect_path_and_query(req.uri())
        );
        if let Ok(loc) = HeaderValue::from_str(&target) {
            return Response::builder()
                .status(StatusCode::PERMANENT_REDIRECT)
                .header(header::LOCATION, loc)
                .body(Body::empty())
                .unwrap();
        }
    }

    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers
        .entry("x-content-type-options")
        .or_insert_with(|| HeaderValue::from_static("nosniff"));
    headers
        .entry("x-frame-options")
        .or_insert_with(|| HeaderValue::from_static("DENY"));
    headers
        .entry("referrer-policy")
        .or_insert_with(|| HeaderValue::from_static("no-referrer"));
    headers
        .entry("cross-origin-opener-policy")
        .or_insert_with(|| HeaderValue::from_static("same-origin"));
    headers
        .entry("permissions-policy")
        .or_insert_with(|| HeaderValue::from_static(PERMISSIONS_POLICY));
    if !state.config.is_localhost {
        headers
            .entry(header::STRICT_TRANSPORT_SECURITY)
            .or_insert_with(|| HeaderValue::from_static("max-age=31536000"));
    }
    resp
}

pub async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

pub async fn parley_icon_png() -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CACHE_CONTROL, "public, max-age=86400")
        .header("X-Content-Type-Options", "nosniff")
        .header("X-Frame-Options", "DENY")
        .header("Referrer-Policy", "no-referrer")
        .body(Body::from(PARLEY_ICON_PNG))
        .unwrap()
}

pub async fn serve_spa(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if !path.is_empty() && path.starts_with("assets/") {
        if let Some(file) = WebAssets::get(path) {
            return asset_response(path, file.data.into_owned(), true);
        }
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }

    if !path.is_empty()
        && !path.contains("..")
        && let Some(file) = WebAssets::get(path)
    {
        return asset_response(path, file.data.into_owned(), false);
    }

    match WebAssets::get("index.html") {
        Some(file) => asset_response("index.html", file.data.into_owned(), false),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Frontend bundle missing. Build web/dist first.",
        )
            .into_response(),
    }
}

fn asset_response(path: &str, bytes: Vec<u8>, immutable: bool) -> Response {
    let mime = match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" | "webmanifest" => "application/json",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };

    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header("X-Content-Type-Options", "nosniff")
        .header("X-Frame-Options", "DENY")
        .header("Referrer-Policy", "no-referrer")
        .header(
            header::CACHE_CONTROL,
            if immutable {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            },
        )
        .body(Body::from(bytes))
        .unwrap();

    if path.ends_with(".html") {
        resp.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'",
            ),
        );
    }
    resp
}
