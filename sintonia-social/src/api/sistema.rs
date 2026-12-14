//! `/health` e `/api/soak/status`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::error::AppResult;
use crate::state::AppState;

type LinhaSoak = (
    String,
    String,
    Option<String>,
    String,
    i64,
    i64,
    i64,
    i64,
    Option<String>,
);

pub async fn health(State(s): State<AppState>) -> (StatusCode, Json<Value>) {
    let banco = sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&s.db)
        .await
        .is_ok();
    let status = if banco {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(json!({
            "status": if banco { "ok" } else { "degradado" },
            "versao": env!("CARGO_PKG_VERSION"),
            "banco": banco,
            "uptime_s": s.iniciado_em.elapsed().as_secs(),
            "youtube_configurado": s.cfg.youtube_configurado(),
            "facebook_configurado": s.cfg.facebook_configurado(),
            "agentes": ["AuthTokenAgent", "StreamMetadataAgent", "SchedulerGoLiveAgent"],
        })),
    )
}

/// Soak em andamento (retrato ao vivo) + última execução gravada no banco.
pub async fn soak_status(State(s): State<AppState>) -> AppResult<Json<Value>> {
    let atual = s.soak.read().await.clone();
    let ultima: Option<LinhaSoak> = sqlx::query_as(
        "SELECT id, started_at, finished_at, status, cycles, ok, platform_errors, \
             unexpected_errors, report_json FROM soak_runs ORDER BY started_at DESC LIMIT 1",
    )
    .fetch_optional(&s.db)
    .await?;
    let ultima = ultima.map(|(id, ini, fim, status, ciclos, ok, plat, inesp, rel)| {
        json!({
            "id": id, "started_at": ini, "finished_at": fim, "status": status,
            "cycles": ciclos, "ok": ok, "platform_errors": plat, "unexpected_errors": inesp,
            "report": rel.and_then(|r| serde_json::from_str::<Value>(&r).ok()),
        })
    });
    Ok(Json(json!({
        "ativo": atual.as_ref().is_some_and(|a| a["status"] == "running"),
        "atual": atual,
        "ultima_execucao": ultima,
    })))
}
