//! **AuthTokenAgent** — mantém o login salvo das plataformas no SQLite e
//! renova os tokens antes de vencerem.
//!
//! - YouTube: `access_token` + `refresh_token` + `expires_at`; renova pelo
//!   refresh_token quando faltar menos que `TOKEN_REFRESH_MARGIN_SECS`.
//! - Facebook: User Token de longa duração → Page Access Token (não expira).
//!   O agente avisa quando o User Token estiver perto de vencer (~60 dias).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration as StdDuration;

use chrono::{Duration, Utc};
use serde::Serialize;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinHandle;

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::models::Platform;
use crate::platforms::PlatformError;
use crate::platforms::facebook::MetaClient;
use crate::platforms::google::GoogleOAuth;
use crate::repo::{self, NovoToken};
use crate::util::agora;

#[derive(Debug, Clone, Serialize)]
pub struct StatusConta {
    pub platform: Platform,
    pub configurado: bool,
    pub conectado: bool,
    pub conta: Option<String>,
    pub expires_at: Option<chrono::DateTime<Utc>>,
    pub user_token_expires_at: Option<chrono::DateTime<Utc>>,
    pub last_refresh_at: Option<chrono::DateTime<Utc>>,
    pub precisa_reconectar: bool,
    pub last_error: Option<String>,
}

#[derive(Clone)]
pub struct AuthTokenAgent {
    db: SqlitePool,
    cfg: Arc<Config>,
    google: Option<GoogleOAuth>,
    meta: Option<MetaClient>,
    /// Uma renovação por vez (várias requisições pedindo token juntas).
    trava: Arc<Mutex<()>>,
    renovacoes: Arc<AtomicU64>,
}

impl std::fmt::Debug for AuthTokenAgent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthTokenAgent").finish_non_exhaustive()
    }
}

impl AuthTokenAgent {
    pub fn new(db: SqlitePool, cfg: Arc<Config>, http: reqwest::Client) -> Self {
        let google = match (&cfg.google_client_id, &cfg.google_client_secret) {
            (Some(id), Some(secret)) => Some(GoogleOAuth {
                http: http.clone(),
                client_id: id.clone(),
                client_secret: secret.clone(),
                auth_url: cfg.google_auth_url.clone(),
                token_url: cfg.google_token_url.clone(),
            }),
            _ => None,
        };
        let meta = match (&cfg.meta_app_id, &cfg.meta_app_secret) {
            (Some(id), Some(secret)) => Some(MetaClient {
                http,
                graph: cfg.graph_url(),
                dialog_base: cfg.meta_dialog_base.clone(),
                versao: cfg.meta_graph_version.clone(),
                app_id: id.clone(),
                app_secret: secret.clone(),
            }),
            _ => None,
        };
        Self {
            db,
            cfg,
            google,
            meta,
            trava: Arc::default(),
            renovacoes: Arc::default(),
        }
    }

    pub fn meta(&self) -> AppResult<&MetaClient> {
        self.meta
            .as_ref()
            .ok_or(AppError::NaoConfigurado(Platform::Facebook))
    }

    fn google(&self) -> AppResult<&GoogleOAuth> {
        self.google
            .as_ref()
            .ok_or(AppError::NaoConfigurado(Platform::Youtube))
    }

    /// Quantas renovações de token já foram feitas (métrica do soak).
    pub fn renovacoes(&self) -> u64 {
        self.renovacoes.load(Ordering::Relaxed)
    }

    // ------------------------------------------------------------------
    // Login (OAuth)
    // ------------------------------------------------------------------

    /// URL para o usuário autorizar no navegador.
    pub async fn iniciar_oauth(&self, p: Platform) -> AppResult<String> {
        let state = uuid::Uuid::new_v4().simple().to_string();
        let url = match p {
            Platform::Youtube => self
                .google()?
                .url_autorizacao(&self.cfg.redirect_uri("youtube"), &state),
            Platform::Facebook => {
                if self.cfg.facebook_page_id.is_none() {
                    return Err(AppError::Validacao(
                        "defina FACEBOOK_PAGE_ID no .env".into(),
                    ));
                }
                self.meta()?
                    .url_autorizacao(&self.cfg.redirect_uri("facebook"), &state)
            }
            Platform::Instagram => {
                return Err(AppError::Validacao(
                    "Instagram não usa login por API: confirme a conta profissional e cole a \
                     URL/Stream Key do Live Producer"
                        .into(),
                ));
            }
        };
        repo::salvar_state(&self.db, &state, p).await?;
        Ok(url)
    }

    pub async fn concluir_youtube(&self, code: &str, state: &str) -> AppResult<()> {
        if !repo::consumir_state(&self.db, state, Platform::Youtube).await? {
            return Err(AppError::Validacao(
                "state do OAuth inválido ou vencido".into(),
            ));
        }
        let t = self
            .google()?
            .trocar_codigo(code, &self.cfg.redirect_uri("youtube"))
            .await
            .map_err(|e| AppError::plataforma(Platform::Youtube, e))?;
        if t.refresh_token.is_none() && repo::token(&self.db, Platform::Youtube).await?.is_none() {
            return Err(AppError::Validacao(
                "o Google não devolveu refresh_token; remova o acesso do app na conta Google e \
                 conecte de novo"
                    .into(),
            ));
        }
        repo::salvar_token(
            &self.db,
            Platform::Youtube,
            NovoToken {
                access_token: &t.access_token,
                refresh_token: t.refresh_token.as_deref(),
                scope: t.scope.as_deref(),
                expires_at: t.expires_in.map(|s| agora() + Duration::seconds(s)),
                user_access_token: None,
                user_token_expires_at: None,
                account_id: None,
                account_name: None,
            },
        )
        .await?;
        tracing::info!("YouTube conectado (login salvo)");
        Ok(())
    }

    pub async fn concluir_facebook(&self, code: &str, state: &str) -> AppResult<()> {
        if !repo::consumir_state(&self.db, state, Platform::Facebook).await? {
            return Err(AppError::Validacao(
                "state do OAuth inválido ou vencido".into(),
            ));
        }
        let curto = self
            .meta()?
            .trocar_codigo(code, &self.cfg.redirect_uri("facebook"))
            .await
            .map_err(|e| AppError::plataforma(Platform::Facebook, e))?;
        self.conectar_facebook_com_token(&curto.access_token).await
    }

    /// Recebe um User Access Token (ex.: do Graph API Explorer), troca pelo de
    /// longa duração e guarda o Page Access Token da página configurada.
    pub async fn conectar_facebook_com_token(&self, user_token: &str) -> AppResult<()> {
        let meta = self.meta()?;
        let page_id = self
            .cfg
            .facebook_page_id
            .as_deref()
            .ok_or_else(|| AppError::Validacao("defina FACEBOOK_PAGE_ID no .env".into()))?;
        let fb = |e: PlatformError| AppError::plataforma(Platform::Facebook, e);
        let longo = meta.token_longa_duracao(user_token).await.map_err(fb)?;
        let pagina = meta
            .token_da_pagina(&longo.access_token, page_id)
            .await
            .map_err(fb)?;
        repo::salvar_token(
            &self.db,
            Platform::Facebook,
            NovoToken {
                access_token: &pagina.access_token,
                refresh_token: None,
                scope: None,
                expires_at: None,
                user_access_token: Some(&longo.access_token),
                user_token_expires_at: longo.expires_in.map(|s| agora() + Duration::seconds(s)),
                account_id: Some(&pagina.id),
                account_name: Some(&pagina.nome),
            },
        )
        .await?;
        tracing::info!(pagina = %pagina.nome, "Facebook conectado (Page Access Token salvo)");
        Ok(())
    }

    pub async fn desconectar(&self, p: Platform) -> AppResult<()> {
        repo::apagar_token(&self.db, p).await
    }

    // ------------------------------------------------------------------
    // Tokens válidos para os outros agentes
    // ------------------------------------------------------------------

    /// access_token do YouTube válido, renovando se estiver perto de vencer.
    pub async fn token_youtube(&self) -> AppResult<String> {
        let t = repo::token(&self.db, Platform::Youtube)
            .await?
            .ok_or(AppError::NaoConectado(Platform::Youtube))?;
        let margem = Duration::seconds(self.cfg.token_refresh_margin_secs.min(60));
        match t.expires_at {
            Some(exp) if exp - agora() <= margem => self.renovar_youtube(false).await,
            _ => Ok(t.access_token),
        }
    }

    /// (page_id, Page Access Token) do Facebook.
    pub async fn token_facebook(&self) -> AppResult<(String, String)> {
        let t = repo::token(&self.db, Platform::Facebook)
            .await?
            .ok_or(AppError::NaoConectado(Platform::Facebook))?;
        let page_id = t
            .account_id
            .or_else(|| self.cfg.facebook_page_id.clone())
            .ok_or_else(|| AppError::Validacao("defina FACEBOOK_PAGE_ID no .env".into()))?;
        Ok((page_id, t.access_token))
    }

    /// Renova o access_token do YouTube pelo refresh_token. Sem `forcar`, não
    /// renova se outro pedido acabou de renovar (fora da margem).
    pub async fn renovar_youtube(&self, forcar: bool) -> AppResult<String> {
        let _guarda = self.trava.lock().await;
        let t = repo::token(&self.db, Platform::Youtube)
            .await?
            .ok_or(AppError::NaoConectado(Platform::Youtube))?;
        let margem = Duration::seconds(self.cfg.token_refresh_margin_secs);
        if !forcar && t.expires_at.is_some_and(|exp| exp - agora() > margem) {
            return Ok(t.access_token);
        }
        let refresh = t.refresh_token.as_deref().ok_or_else(|| {
            AppError::Validacao("YouTube sem refresh_token salvo: conecte de novo".into())
        })?;
        match self.google()?.renovar(refresh).await {
            Ok(novo) => {
                repo::salvar_token(
                    &self.db,
                    Platform::Youtube,
                    NovoToken {
                        access_token: &novo.access_token,
                        refresh_token: novo.refresh_token.as_deref(),
                        scope: novo.scope.as_deref(),
                        expires_at: novo.expires_in.map(|s| agora() + Duration::seconds(s)),
                        user_access_token: None,
                        user_token_expires_at: None,
                        account_id: None,
                        account_name: None,
                    },
                )
                .await?;
                self.renovacoes.fetch_add(1, Ordering::Relaxed);
                tracing::debug!("token do YouTube renovado");
                Ok(novo.access_token)
            }
            Err(e) => {
                if !e.temporario() {
                    let msg = format!("renovação recusada ({e}); conecte o YouTube de novo");
                    repo::marcar_erro_token(&self.db, Platform::Youtube, &msg).await?;
                }
                Err(AppError::plataforma(Platform::Youtube, e))
            }
        }
    }

    pub async fn status(&self) -> AppResult<Vec<StatusConta>> {
        let mut out = Vec::new();
        for (p, configurado) in [
            (Platform::Youtube, self.google.is_some()),
            (
                Platform::Facebook,
                self.meta.is_some() && self.cfg.facebook_page_id.is_some(),
            ),
        ] {
            let t = repo::token(&self.db, p).await?;
            let user_vence = t.as_ref().and_then(|t| t.user_token_expires_at);
            out.push(StatusConta {
                platform: p,
                configurado,
                conectado: t.is_some(),
                conta: t.as_ref().and_then(|t| t.account_name.clone()),
                expires_at: t.as_ref().and_then(|t| t.expires_at),
                user_token_expires_at: user_vence,
                last_refresh_at: t.as_ref().and_then(|t| t.last_refresh_at),
                precisa_reconectar: t.as_ref().is_some_and(|t| t.last_error.is_some())
                    || user_vence.is_some_and(|v| v <= agora()),
                last_error: t.and_then(|t| t.last_error),
            });
        }
        Ok(out)
    }

    // ------------------------------------------------------------------
    // Laço do agente
    // ------------------------------------------------------------------

    /// Uma rodada: renova o que estiver perto de vencer e avisa o resto.
    pub async fn rodada(&self) -> AppResult<()> {
        if let Some(t) = repo::token(&self.db, Platform::Youtube).await? {
            let margem = Duration::seconds(self.cfg.token_refresh_margin_secs);
            let vencendo = t.expires_at.is_none_or(|exp| exp - agora() <= margem);
            if vencendo
                && t.refresh_token.is_some()
                && self.google.is_some()
                && let Err(e) = self.renovar_youtube(false).await
            {
                tracing::warn!(erro = %e, "não consegui renovar o token do YouTube");
            }
        }
        if let Some(t) = repo::token(&self.db, Platform::Facebook).await?
            && let Some(vence) = t.user_token_expires_at
        {
            let falta = vence - agora();
            if falta <= Duration::days(7) && t.last_error.is_none() {
                let msg = format!(
                    "o login do Facebook vence em {} dia(s): conecte de novo na aba Contas",
                    falta.num_days().max(0)
                );
                tracing::warn!("{msg}");
                repo::marcar_erro_token(&self.db, Platform::Facebook, &msg).await?;
            }
        }
        Ok(())
    }

    pub fn iniciar(self, mut parar: watch::Receiver<bool>) -> JoinHandle<()> {
        tokio::spawn(async move {
            let mut tick =
                tokio::time::interval(StdDuration::from_secs(self.cfg.token_refresh_interval_secs));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            tracing::info!("AuthTokenAgent iniciado");
            loop {
                tokio::select! {
                    _ = tick.tick() => {
                        if let Err(e) = self.rodada().await {
                            tracing::warn!(erro = %e, "AuthTokenAgent: rodada falhou");
                        }
                    }
                    _ = parar.changed() => break,
                }
            }
            tracing::info!("AuthTokenAgent parado");
        })
    }
}
