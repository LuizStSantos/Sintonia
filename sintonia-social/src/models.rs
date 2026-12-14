//! Tipos do domínio: plataformas, estados, linhas do banco e respostas da API.

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::util::mascarar;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Youtube,
    Facebook,
    Instagram,
}

impl Platform {
    pub const TODAS: [Platform; 3] = [Platform::Youtube, Platform::Facebook, Platform::Instagram];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Facebook => "facebook",
            Self::Instagram => "instagram",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|p| p.as_str() == s)
    }

    pub fn nome(self) -> &'static str {
        match self {
            Self::Youtube => "YouTube",
            Self::Facebook => "Facebook",
            Self::Instagram => "Instagram",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.nome())
    }
}

/// Estado de uma live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveStatus {
    /// Destinos prontos, com horário marcado no futuro.
    Scheduled,
    /// Destinos prontos, aguardando liberação.
    Ready,
    /// Liberação pedida; alguma plataforma ainda não recebeu o sinal.
    Starting,
    Live,
    Ended,
    Error,
}

impl LiveStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Ready => "ready",
            Self::Starting => "starting",
            Self::Live => "live",
            Self::Ended => "ended",
            Self::Error => "error",
        }
    }
}

/// Estado de um destino (uma plataforma dentro de uma live).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetStatus {
    Pending,
    Ready,
    /// A plataforma ainda não recebe o sinal do encoder (YouTube).
    WaitingSignal,
    Live,
    /// Liberado pelo operador na própria plataforma (Instagram Live Producer).
    Manual,
    Ended,
    Error,
}

impl TargetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::WaitingSignal => "waiting_signal",
            Self::Live => "live",
            Self::Manual => "manual",
            Self::Ended => "ended",
            Self::Error => "error",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "ready" => Self::Ready,
            "waiting_signal" => Self::WaitingSignal,
            "live" => Self::Live,
            "manual" => Self::Manual,
            "ended" => Self::Ended,
            "error" => Self::Error,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct LiveRow {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub auto_publish: bool,
    pub privacy: String,
    pub golive_requested_at: Option<DateTime<Utc>>,
    pub went_live_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub recorrencia_id: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TargetRow {
    pub id: i64,
    pub live_id: String,
    pub platform: String,
    pub status: String,
    pub rtmp_url: Option<String>,
    pub stream_key: Option<String>,
    pub external_id: Option<String>,
    pub last_error: Option<String>,
    pub attempts: i64,
    pub updated_at: DateTime<Utc>,
}

impl TargetRow {
    pub fn plataforma(&self) -> Platform {
        Platform::parse(&self.platform).unwrap_or(Platform::Youtube)
    }
    pub fn estado(&self) -> TargetStatus {
        TargetStatus::parse(&self.status)
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct TokenRow {
    pub platform: String,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub user_access_token: Option<String>,
    pub user_token_expires_at: Option<DateTime<Utc>>,
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    pub last_refresh_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct YoutubeStreamRow {
    pub stream_id: String,
    pub title: String,
    pub ingestion_address: String,
    pub rtmps_ingestion_address: Option<String>,
    pub stream_name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstagramAccount {
    pub username: String,
    /// `creator` (Criador de Conteúdo) ou `business` (Comercial).
    pub account_type: String,
    pub live_enabled: bool,
    pub confirmed_at: Option<DateTime<Utc>>,
}

// ---------------------------------------------------------------------------
// Respostas da API
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetView {
    pub platform: Platform,
    pub status: TargetStatus,
    pub rtmp_url: Option<String>,
    /// Mascarada no painel; completa só em `/api/encoder/active-targets`.
    pub stream_key: Option<String>,
    pub external_id: Option<String>,
    pub last_error: Option<String>,
    pub attempts: i64,
    pub updated_at: DateTime<Utc>,
}

impl TargetView {
    pub fn de(t: &TargetRow, revelar_chave: bool) -> Self {
        Self {
            platform: t.plataforma(),
            status: t.estado(),
            rtmp_url: t.rtmp_url.clone(),
            stream_key: t.stream_key.as_deref().map(|k| {
                if revelar_chave {
                    k.to_string()
                } else {
                    mascarar(k)
                }
            }),
            external_id: t.external_id.clone(),
            last_error: t.last_error.clone(),
            attempts: t.attempts,
            updated_at: t.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveView {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: LiveStatus,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub auto_publish: bool,
    pub privacy: String,
    pub golive_requested_at: Option<DateTime<Utc>>,
    pub went_live_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub targets: Vec<TargetView>,
    /// Programa semanal que criou a live (`null` = live avulsa).
    #[serde(default)]
    pub recorrencia_id: Option<String>,
}

pub fn live_status(s: &str) -> LiveStatus {
    match s {
        "scheduled" => LiveStatus::Scheduled,
        "starting" => LiveStatus::Starting,
        "live" => LiveStatus::Live,
        "ended" => LiveStatus::Ended,
        "error" => LiveStatus::Error,
        _ => LiveStatus::Ready,
    }
}

/// Destino entregue ao encoder (software estilo vMix).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncoderTarget {
    pub platform: Platform,
    pub rtmp_url: String,
    pub stream_key: String,
    pub status: TargetStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncoderLive {
    pub live_id: String,
    pub title: String,
    pub description: String,
    pub status: LiveStatus,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub targets: Vec<EncoderTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncoderResposta {
    pub generated_at: DateTime<Utc>,
    pub lives: Vec<EncoderLive>,
}

/// Estado consolidado da live a partir dos destinos (após liberar).
pub fn consolidar_status_no_ar(estados: &[TargetStatus]) -> LiveStatus {
    let no_ar = estados
        .iter()
        .any(|s| matches!(s, TargetStatus::Live | TargetStatus::Manual));
    let aguardando = estados
        .iter()
        .any(|s| matches!(s, TargetStatus::WaitingSignal | TargetStatus::Ready));
    if no_ar {
        LiveStatus::Live
    } else if aguardando {
        LiveStatus::Starting
    } else {
        LiveStatus::Error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consolidacao() {
        use TargetStatus::*;
        assert_eq!(consolidar_status_no_ar(&[Live, Error]), LiveStatus::Live);
        assert_eq!(
            consolidar_status_no_ar(&[WaitingSignal, Error]),
            LiveStatus::Starting
        );
        assert_eq!(consolidar_status_no_ar(&[Manual]), LiveStatus::Live);
        assert_eq!(consolidar_status_no_ar(&[Error, Error]), LiveStatus::Error);
        assert_eq!(consolidar_status_no_ar(&[]), LiveStatus::Error);
    }

    #[test]
    fn plataformas_ida_e_volta() {
        for p in Platform::TODAS {
            assert_eq!(Platform::parse(p.as_str()), Some(p));
        }
        assert_eq!(Platform::parse("tiktok"), None);
    }
}

// ---------------------------------------------------------------------------
// Programas que se repetem toda semana
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, FromRow)]
pub struct RecorrenciaRow {
    pub id: String,
    pub title: String,
    pub description: String,
    pub dias: String,
    pub hora: String,
    pub platforms: String,
    pub auto_publish: bool,
    pub privacy: String,
    pub ativo: bool,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecorrenciaView {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Dias da semana ISO: 1 = segunda ... 7 = domingo.
    pub dias: Vec<u8>,
    /// Hora local "HH:MM".
    pub hora: String,
    pub platforms: Vec<Platform>,
    pub auto_publish: bool,
    pub privacy: String,
    pub ativo: bool,
    pub last_error: Option<String>,
    /// Próxima ocorrência (UTC), se ativa.
    pub proxima: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
