//! The SPA from `web/dist`, embedded when it exists at build time (`pnpm --dir web build`).
//! Unknown paths outside `/api` get `index.html` so the SPA's router can handle them.

use axum::http::{StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use muster_proto::api::ApiError;
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
#[allow_missing = true]
struct Dist;

const NOT_BUILT: &str = "<!doctype html><meta charset=utf-8><title>Muster</title>\
<p>The web UI is not built. Run <code>pnpm --dir web build</code>, then rebuild muster.</p>";

pub async fn static_file(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        let body = axum::Json(ApiError {
            error: "No such endpoint".into(),
        });
        return (StatusCode::NOT_FOUND, body).into_response();
    }
    if let Some(file) = (!path.is_empty()).then(|| Dist::get(path)).flatten() {
        let mime = file.metadata.mimetype().to_string();
        return ([(header::CONTENT_TYPE, mime)], file.data).into_response();
    }
    match Dist::get("index.html") {
        Some(index) => Html(index.data).into_response(),
        None => Html(NOT_BUILT).into_response(),
    }
}
