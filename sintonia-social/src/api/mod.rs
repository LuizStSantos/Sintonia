//! Rotas HTTP. Três níveis de acesso:
//!
//! - público: `/health`, painel (arquivos estáticos) e callbacks do OAuth
//!   (protegidos pelo `state` de uso único);
//! - painel/controle: `/api/*` com `Authorization: Bearer <ADMIN_TOKEN>`;
//! - encoder (software estilo vMix): `/api/encoder/*` com `X-API-Key`.

mod contas;
mod encoder;
mod lives;
mod painel;
mod recorrencias;
mod sistema;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::header;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use tower_http::trace::TraceLayer;

use crate::error::AppError;
use crate::state::AppState;
use crate::util::segredo_igual;

pub fn router(state: AppState) -> Router {
    let admin = Router::new()
        .route("/auth/status", get(contas::status))
        .route("/auth/youtube/refresh", post(contas::renovar_youtube))
        .route("/auth/facebook/token", post(contas::facebook_com_token))
        .route("/auth/{platform}/url", post(contas::url_oauth))
        .route(
            "/auth/{platform}",
            axum::routing::delete(contas::desconectar),
        )
        .route(
            "/instagram/conta",
            get(contas::instagram_ver).put(contas::instagram_salvar),
        )
        .route(
            "/youtube/stream",
            get(contas::stream_ver).post(contas::stream_garantir),
        )
        .route("/lives", get(lives::listar).post(lives::criar))
        .route("/lives/{id}", get(lives::ver).patch(lives::atualizar))
        .route("/lives/{id}/prepare", post(lives::preparar))
        .route("/lives/{id}/go-live", post(lives::ir_ao_vivo))
        .route("/lives/{id}/end", post(lives::encerrar))
        .route("/lives/{id}/events", get(lives::eventos))
        .route(
            "/recorrencias",
            get(recorrencias::listar).post(recorrencias::criar),
        )
        .route(
            "/recorrencias/{id}",
            axum::routing::patch(recorrencias::alterar).delete(recorrencias::apagar),
        )
        .route("/soak/status", get(sistema::soak_status))
        .route_layer(middleware::from_fn_with_state(state.clone(), exigir_admin));

    let encoder = Router::new()
        .route("/active-targets", get(encoder::destinos_ativos))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            exigir_chave_encoder,
        ));

    Router::new()
        // Rotas fixas antes das genéricas (regra do ecossistema Sintonia).
        .nest("/api/encoder", encoder)
        .nest("/api", admin)
        .route("/health", get(sistema::health))
        .route("/oauth/youtube/callback", get(contas::callback_youtube))
        .route("/oauth/facebook/callback", get(contas::callback_facebook))
        .merge(painel::rotas())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn exigir_admin(
    State(s): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ok = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| segredo_igual(t.trim(), &s.cfg.admin_token));
    if !ok {
        return Err(AppError::NaoAutorizado);
    }
    Ok(next.run(req).await)
}

async fn exigir_chave_encoder(
    State(s): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ok = req
        .headers()
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|k| segredo_igual(k.trim(), &s.cfg.encoder_api_key));
    if !ok {
        return Err(AppError::NaoAutorizado);
    }
    Ok(next.run(req).await)
}
