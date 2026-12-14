//! Google OAuth 2.0 (login do YouTube com renovação por refresh_token).

use serde::Deserialize;

use super::{PlatformError, enviar};

/// Escopo mínimo para criar/gerenciar transmissões no canal.
pub const ESCOPO_YOUTUBE: &str = "https://www.googleapis.com/auth/youtube";

#[derive(Debug, Clone, Deserialize)]
pub struct TokenGoogle {
    pub access_token: String,
    pub expires_in: Option<i64>,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GoogleOAuth {
    pub http: reqwest::Client,
    pub client_id: String,
    pub client_secret: String,
    pub auth_url: String,
    pub token_url: String,
}

impl GoogleOAuth {
    /// URL de consentimento. `access_type=offline` + `prompt=consent` garantem o
    /// refresh_token (login salvo).
    pub fn url_autorizacao(&self, redirect_uri: &str, state: &str) -> String {
        let mut u = url::Url::parse(&self.auth_url).expect("GOOGLE_AUTH_URL válida");
        u.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", ESCOPO_YOUTUBE)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent")
            .append_pair("include_granted_scopes", "true")
            .append_pair("state", state);
        u.into()
    }

    pub async fn trocar_codigo(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<TokenGoogle, PlatformError> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", &self.client_id),
            ("client_secret", &self.client_secret),
        ];
        enviar(self.http.post(&self.token_url).form(&form), 1).await
    }

    pub async fn renovar(&self, refresh_token: &str) -> Result<TokenGoogle, PlatformError> {
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", &self.client_id),
            ("client_secret", &self.client_secret),
        ];
        enviar(self.http.post(&self.token_url).form(&form), 3).await
    }
}
