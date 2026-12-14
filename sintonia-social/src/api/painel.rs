//! Painel web (HTML/CSS/JS sem build), embutido no executável: o mesmo
//! binário roda em Windows, macOS e Linux sem arquivos ao lado.

use axum::Router;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;

use crate::state::AppState;

const INDEX: &str = include_str!("../../web/index.html");
const CSS: &str = include_str!("../../web/app.css");
const JS: &str = include_str!("../../web/app.js");
const LOGICA: &str = include_str!("../../web/logica.js");
const FAVICON: &str = include_str!("../../web/favicon.svg");

fn arquivo(tipo: &'static str, corpo: &'static str) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, tipo),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        corpo,
    )
}

pub fn rotas() -> Router<AppState> {
    Router::new()
        .route(
            "/",
            get(|| async { arquivo("text/html; charset=utf-8", INDEX) }),
        )
        .route(
            "/app.css",
            get(|| async { arquivo("text/css; charset=utf-8", CSS) }),
        )
        .route(
            "/app.js",
            get(|| async { arquivo("text/javascript; charset=utf-8", JS) }),
        )
        .route(
            "/logica.js",
            get(|| async { arquivo("text/javascript; charset=utf-8", LOGICA) }),
        )
        .route(
            "/favicon.svg",
            get(|| async { arquivo("image/svg+xml", FAVICON) }),
        )
}
