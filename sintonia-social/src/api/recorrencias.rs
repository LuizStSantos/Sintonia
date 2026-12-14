//! `/api/recorrencias` — programas que se repetem toda semana.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::agents::recorrencia::{self, AlteracaoRecorrencia, NovaRecorrencia};
use crate::error::AppResult;
use crate::models::RecorrenciaView;
use crate::state::AppState;

pub async fn listar(State(s): State<AppState>) -> AppResult<Json<Vec<RecorrenciaView>>> {
    Ok(Json(recorrencia::listar(&s.db).await?))
}

pub async fn criar(
    State(s): State<AppState>,
    Json(n): Json<NovaRecorrencia>,
) -> AppResult<(StatusCode, Json<RecorrenciaView>)> {
    let v = recorrencia::criar(&s.db, &s.cfg, n).await?;
    // Se a primeira ocorrência já está na janela, cria a live agora.
    if let Err(e) = recorrencia::gerar(&s.db, &s.cfg, &s.metadados).await {
        tracing::warn!(erro = %e, "programa semanal: falha ao gerar a primeira ocorrência");
    }
    Ok((StatusCode::CREATED, Json(v)))
}

pub async fn alterar(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(a): Json<AlteracaoRecorrencia>,
) -> AppResult<Json<RecorrenciaView>> {
    Ok(Json(recorrencia::alterar(&s.db, &id, a).await?))
}

pub async fn apagar(State(s): State<AppState>, Path(id): Path<String>) -> AppResult<StatusCode> {
    recorrencia::apagar(&s.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
