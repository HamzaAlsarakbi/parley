use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

const PARLEY_ICON_PNG: &[u8] = include_bytes!("../../../brand/parley-icon-512.png");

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
