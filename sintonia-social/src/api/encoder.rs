//! `GET /api/encoder/active-targets` — o que o software estilo vMix consulta.
//!
//! Devolve as lives no ar, liberando ou prontas/agendadas para as próximas
//! `ENCODER_LOOKAHEAD_MINUTES`, cada uma com os destinos (servidor RTMP/RTMPS
//! + Stream Key COMPLETA). Autenticação: cabeçalho `X-API-Key`.

use axum::Json;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;

use crate::error::AppResult;
use crate::models::EncoderResposta;
use crate::repo;
use crate::state::AppState;
use crate::util::agora;

pub async fn destinos_ativos(State(s): State<AppState>) -> AppResult<impl IntoResponse> {
    let lives = repo::ativos_para_encoder(&s.db, s.cfg.encoder_lookahead_minutes).await?;
    let corpo = EncoderResposta {
        generated_at: agora(),
        lives,
    };
    // Chaves de transmissão: nada de cache em proxies.
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(corpo)))
}
