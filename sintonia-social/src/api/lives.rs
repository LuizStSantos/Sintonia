//! `/api/lives` — criar, listar, alterar, preparar, liberar e encerrar.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::agents::Origem;
use crate::agents::stream_metadata::{AlteracaoLive, NovaLive};
use crate::error::AppResult;
use crate::models::LiveView;
use crate::repo;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct FiltroLives {
    pub status: Option<String>,
    pub limit: Option<i64>,
}

pub async fn listar(
    State(s): State<AppState>,
    Query(f): Query<FiltroLives>,
) -> AppResult<Json<Vec<LiveView>>> {
    let limite = f.limit.unwrap_or(100).clamp(1, 500);
    Ok(Json(
        repo::listar(&s.db, f.status.as_deref(), limite).await?,
    ))
}

pub async fn criar(
    State(s): State<AppState>,
    Json(n): Json<NovaLive>,
) -> AppResult<(StatusCode, Json<LiveView>)> {
    Ok((StatusCode::CREATED, Json(s.metadados.criar(n).await?)))
}

pub async fn ver(State(s): State<AppState>, Path(id): Path<String>) -> AppResult<Json<LiveView>> {
    Ok(Json(repo::view(&s.db, &id, false).await?))
}

pub async fn atualizar(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(a): Json<AlteracaoLive>,
) -> AppResult<Json<LiveView>> {
    Ok(Json(s.metadados.atualizar(&id, a).await?))
}

pub async fn preparar(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<LiveView>> {
    Ok(Json(s.metadados.preparar(&id).await?))
}

pub async fn ir_ao_vivo(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<LiveView>> {
    Ok(Json(s.agendador.ir_ao_vivo(&id, Origem::Manual).await?))
}

pub async fn encerrar(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<LiveView>> {
    Ok(Json(s.agendador.encerrar(&id).await?))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Evento {
    pub at: DateTime<Utc>,
    pub kind: String,
    pub detail: Option<String>,
}

pub async fn eventos(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<Evento>>> {
    repo::live(&s.db, &id).await?;
    let ev = sqlx::query_as::<_, Evento>(
        "SELECT at, kind, detail FROM live_events WHERE live_id = ? ORDER BY id DESC LIMIT 200",
    )
    .bind(&id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(ev))
}
