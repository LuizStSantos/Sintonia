//! Meta Graph API: login (token de longa duração → Page Access Token) e
//! Live Video API (`/{page-id}/live_videos`, `LIVE_NOW`, encerramento).

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::Value;

use super::{PlatformError, enviar};

/// Permissões para transmitir como página.
pub const ESCOPOS_FACEBOOK: &str =
    "pages_show_list,pages_read_engagement,pages_manage_posts,publish_video";

#[derive(Debug, Clone)]
pub struct MetaClient {
    pub http: reqwest::Client,
    /// `https://graph.facebook.com/v24.0`
    pub graph: String,
    /// `https://www.facebook.com` (o diálogo de login fica em /{versão}/dialog/oauth)
    pub dialog_base: String,
    pub versao: String,
    pub app_id: String,
    pub app_secret: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TokenMeta {
    pub access_token: String,
    pub expires_in: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Pagina {
    pub id: String,
    pub nome: String,
    pub access_token: String,
}

#[derive(Debug, Clone)]
pub struct LiveVideo {
    pub id: String,
    pub secure_stream_url: String,
}

impl MetaClient {
    fn url(&self, caminho: &str) -> String {
        format!("{}/{caminho}", self.graph.trim_end_matches('/'))
    }

    pub fn url_autorizacao(&self, redirect_uri: &str, state: &str) -> String {
        let base = format!(
            "{}/{}/dialog/oauth",
            self.dialog_base.trim_end_matches('/'),
            self.versao
        );
        let mut u = url::Url::parse(&base).expect("META_DIALOG_BASE válida");
        u.query_pairs_mut()
            .append_pair("client_id", &self.app_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("state", state)
            .append_pair("response_type", "code")
            .append_pair("scope", ESCOPOS_FACEBOOK);
        u.into()
    }

    pub async fn trocar_codigo(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<TokenMeta, PlatformError> {
        enviar(
            self.http.get(self.url("oauth/access_token")).query(&[
                ("client_id", self.app_id.as_str()),
                ("client_secret", self.app_secret.as_str()),
                ("redirect_uri", redirect_uri),
                ("code", code),
            ]),
            1,
        )
        .await
    }

    /// Troca um User Access Token (curto) pelo de longa duração (~60 dias).
    pub async fn token_longa_duracao(&self, user_token: &str) -> Result<TokenMeta, PlatformError> {
        enviar(
            self.http.get(self.url("oauth/access_token")).query(&[
                ("grant_type", "fb_exchange_token"),
                ("client_id", self.app_id.as_str()),
                ("client_secret", self.app_secret.as_str()),
                ("fb_exchange_token", user_token),
            ]),
            2,
        )
        .await
    }

    /// Page Access Token da página escolhida. Gerado a partir de um token de
    /// longa duração, ele não expira.
    pub async fn token_da_pagina(
        &self,
        user_token: &str,
        page_id: &str,
    ) -> Result<Pagina, PlatformError> {
        let v: Value = enviar(
            self.http
                .get(self.url("me/accounts"))
                .query(&[("fields", "id,name,access_token"), ("limit", "100")])
                .bearer_auth(user_token),
            3,
        )
        .await?;
        let paginas = v["data"].as_array().cloned().unwrap_or_default();
        paginas
            .iter()
            .find(|p| p["id"].as_str() == Some(page_id))
            .and_then(|p| {
                Some(Pagina {
                    id: p["id"].as_str()?.to_string(),
                    nome: p["name"].as_str().unwrap_or_default().to_string(),
                    access_token: p["access_token"].as_str()?.to_string(),
                })
            })
            .ok_or_else(|| {
                PlatformError::Resposta(format!(
                    "a página {page_id} não aparece em /me/accounts (o usuário é administrador dela?)"
                ))
            })
    }

    /// Cria o live_video. Agendado (SCHEDULED_UNPUBLISHED) só quando o horário
    /// cabe na janela da Meta (10 min a 7 dias); senão UNPUBLISHED, que a
    /// liberação (LIVE_NOW) publica.
    pub async fn criar_live(
        &self,
        page_token: &str,
        page_id: &str,
        titulo: &str,
        descricao: &str,
        agendado: Option<DateTime<Utc>>,
        agora: DateTime<Utc>,
    ) -> Result<LiveVideo, PlatformError> {
        let mut form: Vec<(&str, String)> = vec![
            ("title", titulo.to_string()),
            ("description", descricao.to_string()),
        ];
        match agendado
            .filter(|d| *d - agora >= Duration::minutes(10) && *d - agora <= Duration::days(7))
        {
            Some(d) => {
                form.push(("status", "SCHEDULED_UNPUBLISHED".into()));
                form.push(("planned_start_time", d.timestamp().to_string()));
            }
            None => form.push(("status", "UNPUBLISHED".into())),
        }
        let v: Value = enviar(
            self.http
                .post(self.url(&format!("{page_id}/live_videos")))
                .bearer_auth(page_token)
                .form(&form),
            1,
        )
        .await?;
        let id = v["id"]
            .as_str()
            .ok_or_else(|| PlatformError::Resposta("live_video sem id".into()))?
            .to_string();
        let url = match v["secure_stream_url"].as_str() {
            Some(u) => u.to_string(),
            None => {
                let d: Value = enviar(
                    self.http
                        .get(self.url(&id))
                        .bearer_auth(page_token)
                        .query(&[("fields", "id,secure_stream_url,stream_url,status")]),
                    3,
                )
                .await?;
                d["secure_stream_url"]
                    .as_str()
                    .ok_or_else(|| {
                        PlatformError::Resposta("live_video sem secure_stream_url".into())
                    })?
                    .to_string()
            }
        };
        Ok(LiveVideo {
            id,
            secure_stream_url: url,
        })
    }

    /// POST /{live_video_id} com os campos dados (título, LIVE_NOW, encerrar...).
    pub async fn atualizar_live(
        &self,
        page_token: &str,
        live_video_id: &str,
        campos: &[(&str, &str)],
    ) -> Result<(), PlatformError> {
        let _: Value = enviar(
            self.http
                .post(self.url(live_video_id))
                .bearer_auth(page_token)
                .form(campos),
            3,
        )
        .await?;
        Ok(())
    }

    pub async fn ir_ao_vivo(&self, page_token: &str, id: &str) -> Result<(), PlatformError> {
        self.atualizar_live(page_token, id, &[("status", "LIVE_NOW")])
            .await
    }

    pub async fn encerrar(&self, page_token: &str, id: &str) -> Result<(), PlatformError> {
        self.atualizar_live(page_token, id, &[("end_live_video", "true")])
            .await
    }
}
