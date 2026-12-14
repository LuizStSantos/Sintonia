//! Configuração lida do ambiente (`.env` opcional). Ver `.env.example`.

use std::env;
use std::net::SocketAddr;

use anyhow::{Context, bail};

/// Privacidade padrão das transmissões do YouTube.
pub const PRIVACIDADES: [&str; 3] = ["public", "unlisted", "private"];

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    /// Endereço público deste serviço (para os redirects do OAuth).
    pub public_base_url: String,
    /// Token do painel / API de controle (`Authorization: Bearer ...`).
    pub admin_token: String,
    /// Chave do software estilo vMix (`X-API-Key`).
    pub encoder_api_key: String,

    // YouTube (Google OAuth 2.0)
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub google_auth_url: String,
    pub google_token_url: String,
    pub youtube_api_base: String,
    pub youtube_privacy: String,
    pub youtube_prefer_rtmps: bool,
    pub youtube_stream_title: String,

    // Meta (Facebook / Graph API)
    pub meta_app_id: Option<String>,
    pub meta_app_secret: Option<String>,
    pub facebook_page_id: Option<String>,
    pub meta_graph_base: String,
    pub meta_graph_version: String,
    pub meta_dialog_base: String,

    // Instagram
    /// Aceita `rtmp://` (sem TLS) no destino do Instagram. Só para testes/soak.
    pub instagram_allow_insecure_rtmp: bool,

    // Agentes
    pub scheduler_interval_secs: u64,
    /// Antecedência da liberação automática (0 = exatamente no horário).
    pub golive_lead_secs: i64,
    /// Por quanto tempo insistir na liberação quando a plataforma ainda não
    /// recebe o sinal do encoder.
    pub golive_retry_minutes: i64,
    pub token_refresh_interval_secs: u64,
    /// Renova o token quando faltar menos que isto para vencer.
    pub token_refresh_margin_secs: i64,
    /// `active-targets` inclui lives agendadas até este tempo à frente.
    pub encoder_lookahead_minutes: i64,
    /// Com quanta antecedência criar a live de um programa semanal.
    pub recorrencia_antecedencia_horas: i64,
}

fn var(nome: &str) -> Option<String> {
    env::var(nome)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn var_ou(nome: &str, padrao: &str) -> String {
    var(nome).unwrap_or_else(|| padrao.to_string())
}

fn var_num<T: std::str::FromStr>(nome: &str, padrao: T) -> anyhow::Result<T> {
    match var(nome) {
        None => Ok(padrao),
        Some(v) => v
            .parse()
            .map_err(|_| anyhow::anyhow!("{nome}: número inválido ({v})")),
    }
}

fn var_bool(nome: &str, padrao: bool) -> bool {
    match var(nome).as_deref() {
        Some("1" | "true" | "sim" | "yes" | "on") => true,
        Some("0" | "false" | "nao" | "não" | "no" | "off") => false,
        _ => padrao,
    }
}

impl Config {
    /// Valores padrão de produção, com os dois segredos informados.
    pub fn base(admin_token: impl Into<String>, encoder_api_key: impl Into<String>) -> Self {
        let versao = "v24.0".to_string();
        Self {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 8787)),
            database_url: "sqlite://sintonia-social.db".into(),
            public_base_url: "http://127.0.0.1:8787".into(),
            admin_token: admin_token.into(),
            encoder_api_key: encoder_api_key.into(),
            google_client_id: None,
            google_client_secret: None,
            google_auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            google_token_url: "https://oauth2.googleapis.com/token".into(),
            youtube_api_base: "https://www.googleapis.com/youtube/v3".into(),
            youtube_privacy: "public".into(),
            youtube_prefer_rtmps: true,
            youtube_stream_title: "Sintonia Social — stream fixo".into(),
            meta_app_id: None,
            meta_app_secret: None,
            facebook_page_id: None,
            meta_graph_base: "https://graph.facebook.com".into(),
            meta_dialog_base: "https://www.facebook.com".into(),
            meta_graph_version: versao,
            instagram_allow_insecure_rtmp: false,
            scheduler_interval_secs: 15,
            golive_lead_secs: 0,
            golive_retry_minutes: 10,
            token_refresh_interval_secs: 60,
            token_refresh_margin_secs: 600,
            encoder_lookahead_minutes: 120,
            recorrencia_antecedencia_horas: 24,
        }
    }

    pub fn from_env() -> anyhow::Result<Self> {
        let admin = var("ADMIN_TOKEN").context("ADMIN_TOKEN não definido (ver .env.example)")?;
        let encoder =
            var("ENCODER_API_KEY").context("ENCODER_API_KEY não definido (ver .env.example)")?;
        let mut c = Self::base(admin, encoder);
        if let Some(v) = var("BIND_ADDR") {
            c.bind_addr = v
                .parse()
                .with_context(|| format!("BIND_ADDR inválido: {v}"))?;
        }
        c.database_url = var_ou("DATABASE_URL", &c.database_url);
        c.public_base_url = var_ou("PUBLIC_BASE_URL", &format!("http://{}", c.bind_addr));
        c.google_client_id = var("GOOGLE_CLIENT_ID");
        c.google_client_secret = var("GOOGLE_CLIENT_SECRET");
        c.google_auth_url = var_ou("GOOGLE_AUTH_URL", &c.google_auth_url);
        c.google_token_url = var_ou("GOOGLE_TOKEN_URL", &c.google_token_url);
        c.youtube_api_base = var_ou("YOUTUBE_API_BASE", &c.youtube_api_base);
        c.youtube_privacy = var_ou("YOUTUBE_PRIVACY", &c.youtube_privacy);
        c.youtube_prefer_rtmps = var_bool("YOUTUBE_PREFER_RTMPS", true);
        c.youtube_stream_title = var_ou("YOUTUBE_STREAM_TITLE", &c.youtube_stream_title);
        c.meta_app_id = var("META_APP_ID");
        c.meta_app_secret = var("META_APP_SECRET");
        c.facebook_page_id = var("FACEBOOK_PAGE_ID");
        c.meta_graph_base = var_ou("META_GRAPH_BASE", &c.meta_graph_base);
        c.meta_graph_version = var_ou("META_GRAPH_VERSION", &c.meta_graph_version);
        c.meta_dialog_base = var_ou("META_DIALOG_BASE", &c.meta_dialog_base);
        c.instagram_allow_insecure_rtmp = var_bool("INSTAGRAM_ALLOW_INSECURE_RTMP", false);
        c.scheduler_interval_secs = var_num("SCHEDULER_INTERVAL_SECS", c.scheduler_interval_secs)?;
        c.golive_lead_secs = var_num("GOLIVE_LEAD_SECS", c.golive_lead_secs)?;
        c.golive_retry_minutes = var_num("GOLIVE_RETRY_MINUTES", c.golive_retry_minutes)?;
        c.token_refresh_interval_secs =
            var_num("TOKEN_REFRESH_INTERVAL_SECS", c.token_refresh_interval_secs)?;
        c.token_refresh_margin_secs =
            var_num("TOKEN_REFRESH_MARGIN_SECS", c.token_refresh_margin_secs)?;
        c.encoder_lookahead_minutes =
            var_num("ENCODER_LOOKAHEAD_MINUTES", c.encoder_lookahead_minutes)?;
        c.recorrencia_antecedencia_horas = var_num(
            "RECORRENCIA_ANTECEDENCIA_HORAS",
            c.recorrencia_antecedencia_horas,
        )?;
        c.validar()?;
        Ok(c)
    }

    pub fn validar(&self) -> anyhow::Result<()> {
        if self.admin_token.len() < 16 {
            bail!("ADMIN_TOKEN precisa de pelo menos 16 caracteres");
        }
        if self.encoder_api_key.len() < 16 {
            bail!("ENCODER_API_KEY precisa de pelo menos 16 caracteres");
        }
        if self.admin_token == self.encoder_api_key {
            bail!("ADMIN_TOKEN e ENCODER_API_KEY devem ser diferentes");
        }
        if !PRIVACIDADES.contains(&self.youtube_privacy.as_str()) {
            bail!("YOUTUBE_PRIVACY deve ser public, unlisted ou private");
        }
        if self.scheduler_interval_secs == 0 || self.token_refresh_interval_secs == 0 {
            bail!("intervalos dos agentes precisam ser maiores que zero");
        }
        Ok(())
    }

    pub fn youtube_configurado(&self) -> bool {
        self.google_client_id.is_some() && self.google_client_secret.is_some()
    }

    pub fn facebook_configurado(&self) -> bool {
        self.meta_app_id.is_some() && self.meta_app_secret.is_some()
    }

    pub fn redirect_uri(&self, plataforma: &str) -> String {
        format!(
            "{}/oauth/{plataforma}/callback",
            self.public_base_url.trim_end_matches('/')
        )
    }

    /// Base da Graph API já com a versão: `https://graph.facebook.com/v24.0`.
    pub fn graph_url(&self) -> String {
        format!(
            "{}/{}",
            self.meta_graph_base.trim_end_matches('/'),
            self.meta_graph_version
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segredos_curtos_ou_iguais_sao_recusados() {
        assert!(Config::base("curto", "x".repeat(16)).validar().is_err());
        let s = "a".repeat(20);
        assert!(Config::base(s.clone(), s).validar().is_err());
        assert!(
            Config::base("a".repeat(20), "b".repeat(20))
                .validar()
                .is_ok()
        );
    }

    #[test]
    fn redirect_e_graph() {
        let c = Config::base("a".repeat(20), "b".repeat(20));
        assert_eq!(
            c.redirect_uri("youtube"),
            "http://127.0.0.1:8787/oauth/youtube/callback"
        );
        assert_eq!(c.graph_url(), "https://graph.facebook.com/v24.0");
    }
}
