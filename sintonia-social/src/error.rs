//! Erros da API, sempre em JSON: `{"erro": "codigo", "mensagem": "..."}`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::models::Platform;
use crate::platforms::PlatformError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Validacao(String),
    #[error("não encontrado: {0}")]
    NaoEncontrado(String),
    #[error("não autorizado")]
    NaoAutorizado,
    #[error("{0}")]
    Conflito(String),
    #[error("{0} não está conectado (faça o login na aba Contas)")]
    NaoConectado(Platform),
    #[error("{0} não está configurado no servidor (.env)")]
    NaoConfigurado(Platform),
    #[error("{plataforma}: {erro}")]
    Plataforma {
        plataforma: Platform,
        erro: PlatformError,
    },
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Interno(#[from] anyhow::Error),
}

impl AppError {
    pub fn plataforma(plataforma: Platform, erro: PlatformError) -> Self {
        Self::Plataforma { plataforma, erro }
    }

    fn status_e_codigo(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Validacao(_) => (StatusCode::UNPROCESSABLE_ENTITY, "validacao"),
            Self::NaoEncontrado(_) => (StatusCode::NOT_FOUND, "nao_encontrado"),
            Self::NaoAutorizado => (StatusCode::UNAUTHORIZED, "nao_autorizado"),
            Self::Conflito(_) => (StatusCode::CONFLICT, "conflito"),
            Self::NaoConectado(_) => (StatusCode::PRECONDITION_FAILED, "nao_conectado"),
            Self::NaoConfigurado(_) => (StatusCode::PRECONDITION_FAILED, "nao_configurado"),
            Self::Plataforma { .. } => (StatusCode::BAD_GATEWAY, "falha_plataforma"),
            Self::Db(_) | Self::Interno(_) => (StatusCode::INTERNAL_SERVER_ERROR, "interno"),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, codigo) = self.status_e_codigo();
        let mensagem = match &self {
            // Detalhes internos só no log.
            Self::Db(e) => {
                tracing::error!(erro = %e, "erro no banco");
                "erro interno no banco de dados".to_string()
            }
            Self::Interno(e) => {
                tracing::error!(erro = ?e, "erro interno");
                "erro interno".to_string()
            }
            outro => outro.to_string(),
        };
        (
            status,
            Json(json!({ "erro": codigo, "mensagem": mensagem })),
        )
            .into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;
