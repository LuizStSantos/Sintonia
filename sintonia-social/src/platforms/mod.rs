//! Clientes HTTP das plataformas. Todas as URLs base vêm da configuração, o que
//! permite apontar para o simulador (`crate::simulador`) nos testes e no soak.

pub mod facebook;
pub mod google;
pub mod instagram;
pub mod youtube;

use std::time::Duration;

use reqwest::{RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("falha de rede: {0}")]
    Rede(String),
    #[error("HTTP {status}: {mensagem} ({motivo})")]
    Api {
        status: u16,
        motivo: String,
        mensagem: String,
    },
    /// A plataforma ainda não recebe o sinal do encoder (tentar de novo).
    #[error("aguardando sinal do encoder: {0}")]
    SemSinal(String),
    /// Token recusado: precisa renovar ou reconectar.
    #[error("token recusado: {0}")]
    TokenRecusado(String),
    #[error("resposta inesperada: {0}")]
    Resposta(String),
}

impl PlatformError {
    /// Vale tentar de novo depois (rede, 5xx, 429, sem sinal)?
    pub fn temporario(&self) -> bool {
        match self {
            Self::Rede(_) | Self::SemSinal(_) => true,
            Self::Api { status, .. } => *status >= 500 || *status == 429,
            Self::TokenRecusado(_) | Self::Resposta(_) => false,
        }
    }
}

impl From<reqwest::Error> for PlatformError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_decode() {
            Self::Resposta(e.to_string())
        } else {
            Self::Rede(e.to_string())
        }
    }
}

pub fn cliente_http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("sintonia-social/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .expect("cliente HTTP (rustls) deve inicializar")
}

/// Extrai `motivo` e `mensagem` dos formatos de erro do Google e da Meta.
fn ler_erro(status: StatusCode, corpo: &str) -> (String, String) {
    let v: Value = serde_json::from_str(corpo).unwrap_or(Value::Null);
    let err = &v["error"];
    // Google: {"error":{"code":403,"message":"...","errors":[{"reason":"..."}]}}
    // Google OAuth: {"error":"invalid_grant","error_description":"..."}
    // Meta: {"error":{"message":"...","type":"OAuthException","code":190}}
    let motivo = err["errors"][0]["reason"]
        .as_str()
        .or_else(|| err["type"].as_str())
        .or_else(|| err.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| status.as_str().to_string());
    let mensagem = err["message"]
        .as_str()
        .or_else(|| v["error_description"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| corpo.chars().take(300).collect());
    (motivo, mensagem)
}

/// Envia e decodifica JSON. `tentativas` > 1 só para chamadas idempotentes
/// (consultas e transições), com espera crescente entre elas.
pub async fn enviar<T: DeserializeOwned>(
    req: RequestBuilder,
    tentativas: u32,
) -> Result<T, PlatformError> {
    let mut ultima = PlatformError::Rede("nenhuma tentativa".into());
    for n in 0..tentativas.max(1) {
        if n > 0 {
            tokio::time::sleep(Duration::from_millis(300 * 2u64.pow(n - 1))).await;
        }
        let Some(r) = req.try_clone() else {
            return enviar_uma(req).await;
        };
        match enviar_uma(r).await {
            Ok(v) => return Ok(v),
            Err(e) if e.temporario() && !matches!(e, PlatformError::SemSinal(_)) => ultima = e,
            Err(e) => return Err(e),
        }
    }
    Err(ultima)
}

async fn enviar_uma<T: DeserializeOwned>(req: RequestBuilder) -> Result<T, PlatformError> {
    let resp: Response = req.send().await?;
    let status = resp.status();
    let corpo = resp.text().await?;
    if status.is_success() {
        let corpo = if corpo.trim().is_empty() {
            "null"
        } else {
            &corpo
        };
        return serde_json::from_str(corpo).map_err(|e| {
            PlatformError::Resposta(format!(
                "{e}: {}",
                corpo.chars().take(200).collect::<String>()
            ))
        });
    }
    let (motivo, mensagem) = ler_erro(status, &corpo);
    if status == StatusCode::UNAUTHORIZED
        || motivo == "OAuthException" && corpo.contains("\"code\":190")
    {
        return Err(PlatformError::TokenRecusado(mensagem));
    }
    Err(PlatformError::Api {
        status: status.as_u16(),
        motivo,
        mensagem,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_erro_do_google_e_da_meta() {
        let (m, _) = ler_erro(
            StatusCode::FORBIDDEN,
            r#"{"error":{"code":403,"message":"x","errors":[{"reason":"errorStreamInactive"}]}}"#,
        );
        assert_eq!(m, "errorStreamInactive");
        let (m, d) = ler_erro(
            StatusCode::BAD_REQUEST,
            r#"{"error":"invalid_grant","error_description":"Token has been expired"}"#,
        );
        assert_eq!(
            (m.as_str(), d.as_str()),
            ("invalid_grant", "Token has been expired")
        );
        let (m, _) = ler_erro(
            StatusCode::BAD_REQUEST,
            r#"{"error":{"message":"bad","type":"OAuthException","code":100}}"#,
        );
        assert_eq!(m, "OAuthException");
    }

    #[test]
    fn temporarios() {
        let api = |status| PlatformError::Api {
            status,
            motivo: String::new(),
            mensagem: String::new(),
        };
        assert!(api(503).temporario());
        assert!(api(429).temporario());
        assert!(!api(400).temporario());
        assert!(PlatformError::SemSinal(String::new()).temporario());
    }
}
