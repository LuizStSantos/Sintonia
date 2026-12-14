//! **StreamMetadataAgent** — cria e atualiza as lives e prepara os destinos:
//!
//! - YouTube: garante o liveStream fixo (reutilizável), cria o liveBroadcast
//!   com título/descrição/horário e faz o `bind`. URL/chave = as do stream fixo.
//! - Facebook: cria o `live_video` na página e separa o `secure_stream_url`
//!   em servidor + Stream Key.
//! - Instagram (opcional): valida o pré-requisito (conta profissional com Live
//!   liberada) e a URL/Stream Key coladas do Instagram Live Producer.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use crate::agents::auth_token::AuthTokenAgent;
use crate::config::{Config, PRIVACIDADES};
use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::platforms::instagram;
use crate::platforms::youtube::{DadosTransmissao, YouTubeClient};
use crate::repo;
use crate::util::{agora, separar_url_ingestao, trunc};

#[derive(Debug, Clone, Deserialize)]
pub struct DestinoInstagram {
    pub rtmp_url: String,
    #[serde(default)]
    pub stream_key: String,
}

/// Corpo de `POST /api/lives`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NovaLive {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub auto_publish: bool,
    #[serde(default)]
    pub privacy: Option<String>,
    /// Plataformas com API (`youtube`, `facebook`). Padrão: as duas.
    #[serde(default)]
    pub platforms: Option<Vec<Platform>>,
    /// Destino opcional do Instagram (Live Producer).
    #[serde(default)]
    pub instagram: Option<DestinoInstagram>,
    /// Programa semanal + horário oficial da ocorrência (só uso interno).
    #[serde(skip)]
    pub ocorrencia: Option<(String, DateTime<Utc>)>,
}

/// Corpo de `PATCH /api/lives/{id}`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AlteracaoLive {
    pub title: Option<String>,
    pub description: Option<String>,
    /// `null` explícito não é suportado: para tirar o horário, crie outra live.
    pub scheduled_at: Option<DateTime<Utc>>,
    pub auto_publish: Option<bool>,
    pub instagram: Option<DestinoInstagram>,
    /// Visibilidade no YouTube: `public`, `unlisted` ou `private`.
    #[serde(default)]
    pub privacy: Option<String>,
}

#[derive(Clone)]
pub struct StreamMetadataAgent {
    db: SqlitePool,
    cfg: Arc<Config>,
    auth: AuthTokenAgent,
    youtube: YouTubeClient,
    /// Só um "garantir stream fixo" por vez (evita criar dois liveStreams).
    trava_stream: Arc<Mutex<()>>,
}

impl std::fmt::Debug for StreamMetadataAgent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamMetadataAgent")
            .finish_non_exhaustive()
    }
}

pub fn validar_texto(title: &str, description: &str) -> AppResult<()> {
    let n = title.trim().chars().count();
    if n == 0 {
        return Err(AppError::Validacao("o título é obrigatório".into()));
    }
    if n > 100 {
        return Err(AppError::Validacao(
            "o título passa de 100 caracteres (limite do YouTube)".into(),
        ));
    }
    if title.contains('<') || title.contains('>') {
        return Err(AppError::Validacao(
            "o título não pode ter < ou > (o YouTube recusa)".into(),
        ));
    }
    if description.chars().count() > 5000 {
        return Err(AppError::Validacao(
            "a descrição passa de 5000 caracteres".into(),
        ));
    }
    if description.contains('<') || description.contains('>') {
        return Err(AppError::Validacao(
            "a descrição não pode ter < ou > (o YouTube recusa)".into(),
        ));
    }
    Ok(())
}

impl StreamMetadataAgent {
    pub fn new(
        db: SqlitePool,
        cfg: Arc<Config>,
        auth: AuthTokenAgent,
        http: reqwest::Client,
    ) -> Self {
        let youtube = YouTubeClient {
            http,
            base: cfg.youtube_api_base.clone(),
        };
        Self {
            db,
            cfg,
            auth,
            youtube,
            trava_stream: Arc::default(),
        }
    }

    pub fn youtube(&self) -> &YouTubeClient {
        &self.youtube
    }

    /// Cria a live e prepara os destinos. Uma plataforma que falhar não
    /// impede as outras: o destino fica `error` e pode ser refeito com
    /// `POST /api/lives/{id}/prepare`.
    pub async fn criar(&self, n: NovaLive) -> AppResult<LiveView> {
        let title = n.title.trim().to_string();
        let description = n.description.trim().to_string();
        validar_texto(&title, &description)?;
        let privacy = n
            .privacy
            .unwrap_or_else(|| self.cfg.youtube_privacy.clone());
        if !PRIVACIDADES.contains(&privacy.as_str()) {
            return Err(AppError::Validacao(
                "privacy deve ser public, unlisted ou private".into(),
            ));
        }
        if n.auto_publish && n.scheduled_at.is_none() {
            return Err(AppError::Validacao(
                "auto_publish precisa de scheduled_at (liberação automática no horário)".into(),
            ));
        }
        let mut plataformas: Vec<Platform> = Vec::new();
        for p in n
            .platforms
            .unwrap_or_else(|| vec![Platform::Youtube, Platform::Facebook])
        {
            if p != Platform::Instagram && !plataformas.contains(&p) {
                plataformas.push(p);
            }
        }
        // Instagram: pré-requisito + destino validados ANTES de gravar.
        let destino_ig = match &n.instagram {
            Some(d) => Some(self.validar_instagram(d).await?),
            None => None,
        };
        if destino_ig.is_some() {
            plataformas.push(Platform::Instagram);
        }
        if plataformas.is_empty() {
            return Err(AppError::Validacao("escolha pelo menos um destino".into()));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let scheduled_at = n.scheduled_at.map(trunc);
        repo::inserir_live(
            &self.db,
            &id,
            &title,
            &description,
            scheduled_at,
            n.auto_publish,
            &privacy,
            &plataformas,
            n.ocorrencia.as_ref().map(|(r, em)| (r.as_str(), *em)),
        )
        .await?;
        repo::evento(&self.db, &id, "criada", None).await;
        if let Some((url, chave)) = destino_ig {
            self.gravar_instagram(&id, &url, &chave).await?;
        }
        self.preparar(&id).await
    }

    async fn validar_instagram(&self, d: &DestinoInstagram) -> AppResult<(String, String)> {
        let conta = repo::instagram(&self.db).await?;
        instagram::validar_conta(conta.as_ref()).map_err(AppError::Validacao)?;
        instagram::validar_destino(
            &d.rtmp_url,
            &d.stream_key,
            self.cfg.instagram_allow_insecure_rtmp,
        )
        .map_err(AppError::Validacao)
    }

    async fn gravar_instagram(&self, live_id: &str, url: &str, chave: &str) -> AppResult<()> {
        let alvo = repo::targets(&self.db, live_id)
            .await?
            .into_iter()
            .find(|t| t.plataforma() == Platform::Instagram);
        if let Some(t) = alvo {
            repo::atualizar_target(
                &self.db,
                t.id,
                TargetStatus::Ready,
                Some(url),
                Some(chave),
                None,
                None,
            )
            .await?;
        }
        Ok(())
    }

    /// Prepara (ou refaz) os destinos pendentes/com erro e recalcula o estado.
    pub async fn preparar(&self, live_id: &str) -> AppResult<LiveView> {
        let live = repo::live(&self.db, live_id).await?;
        if matches!(live_status(&live.status), LiveStatus::Ended) {
            return Err(AppError::Conflito("a live já foi encerrada".into()));
        }
        for t in repo::targets(&self.db, live_id).await? {
            if !matches!(t.estado(), TargetStatus::Pending | TargetStatus::Error) {
                continue;
            }
            let r = match t.plataforma() {
                Platform::Youtube => self.preparar_youtube(&live, &t).await,
                Platform::Facebook => self.preparar_facebook(&live, &t).await,
                Platform::Instagram => Err(AppError::Validacao(
                    "destino do Instagram sem URL/Stream Key (cole do Live Producer)".into(),
                )),
            };
            if let Err(e) = r {
                tracing::warn!(live_id, plataforma = %t.plataforma(), erro = %e, "destino não preparado");
                let msg = e.to_string();
                repo::atualizar_target(
                    &self.db,
                    t.id,
                    TargetStatus::Error,
                    None,
                    None,
                    None,
                    Some(&msg),
                )
                .await?;
                repo::evento(&self.db, live_id, "erro_destino", Some(&msg)).await;
            }
        }
        // Estado da live antes de liberar: agendada / pronta / erro.
        if matches!(
            live_status(&live.status),
            LiveStatus::Scheduled | LiveStatus::Ready | LiveStatus::Error
        ) {
            let alvos = repo::targets(&self.db, live_id).await?;
            let algum_pronto = alvos.iter().any(|t| t.estado() == TargetStatus::Ready);
            let novo = if !algum_pronto {
                LiveStatus::Error
            } else if live.scheduled_at.is_some_and(|d| d > agora()) {
                LiveStatus::Scheduled
            } else {
                LiveStatus::Ready
            };
            let erro = (!algum_pronto).then_some("nenhum destino ficou pronto");
            repo::definir_status(&self.db, live_id, novo, erro).await?;
        }
        repo::view(&self.db, live_id, false).await
    }

    /// Garante o liveStream fixo do YouTube (cria uma vez, reaproveita sempre).
    pub async fn garantir_stream_youtube(&self) -> AppResult<YoutubeStreamRow> {
        let _guarda = self.trava_stream.lock().await;
        if let Some(s) = repo::youtube_stream(&self.db).await? {
            return Ok(s);
        }
        let token = self.auth.token_youtube().await?;
        let s = self
            .youtube
            .criar_stream(&token, &self.cfg.youtube_stream_title)
            .await
            .map_err(|e| AppError::plataforma(Platform::Youtube, e))?;
        repo::salvar_youtube_stream(
            &self.db,
            &s.id,
            &self.cfg.youtube_stream_title,
            &s.ingestion_address,
            s.rtmps_ingestion_address.as_deref(),
            &s.stream_name,
        )
        .await?;
        tracing::info!(stream_id = %s.id, "stream fixo do YouTube criado");
        repo::youtube_stream(&self.db)
            .await?
            .ok_or_else(|| AppError::Interno(anyhow::anyhow!("stream fixo não gravado")))
    }

    /// Confere o stream fixo no YouTube e recria se tiver sido apagado lá.
    pub async fn verificar_stream_youtube(&self) -> AppResult<YoutubeStreamRow> {
        let s = self.garantir_stream_youtube().await?;
        let token = self.auth.token_youtube().await?;
        let existe = self
            .youtube
            .buscar_stream(&token, &s.stream_id)
            .await
            .map_err(|e| AppError::plataforma(Platform::Youtube, e))?;
        if existe.is_some() {
            return Ok(s);
        }
        tracing::warn!(stream_id = %s.stream_id, "stream fixo sumiu do YouTube; criando outro");
        sqlx::query("DELETE FROM youtube_stream WHERE id = 1")
            .execute(&self.db)
            .await?;
        self.garantir_stream_youtube().await
    }

    async fn preparar_youtube(&self, live: &LiveRow, t: &TargetRow) -> AppResult<()> {
        let stream = self.garantir_stream_youtube().await?;
        let token = self.auth.token_youtube().await?;
        let yt = |e| AppError::plataforma(Platform::Youtube, e);
        let dados = DadosTransmissao {
            title: &live.title,
            description: &live.description,
            scheduled_at: live.scheduled_at.unwrap_or_else(agora),
            privacy: &live.privacy,
        };
        // Reaproveita o broadcast se uma tentativa anterior já o criou.
        let broadcast_id = match &t.external_id {
            Some(id) => id.clone(),
            None => {
                let id = self
                    .youtube
                    .criar_transmissao(&token, &dados)
                    .await
                    .map_err(yt)?;
                // Grava já o id para não duplicar o broadcast numa nova tentativa.
                sqlx::query("UPDATE live_targets SET external_id = ? WHERE id = ?")
                    .bind(&id)
                    .bind(t.id)
                    .execute(&self.db)
                    .await?;
                id
            }
        };
        self.youtube
            .vincular(&token, &broadcast_id, &stream.stream_id)
            .await
            .map_err(yt)?;
        let url = match (
            &stream.rtmps_ingestion_address,
            self.cfg.youtube_prefer_rtmps,
        ) {
            (Some(rtmps), true) => rtmps.clone(),
            _ => stream.ingestion_address.clone(),
        };
        repo::atualizar_target(
            &self.db,
            t.id,
            TargetStatus::Ready,
            Some(&url),
            Some(&stream.stream_name),
            Some(&broadcast_id),
            None,
        )
        .await?;
        repo::evento(&self.db, &live.id, "youtube_pronto", Some(&broadcast_id)).await;
        Ok(())
    }

    async fn preparar_facebook(&self, live: &LiveRow, t: &TargetRow) -> AppResult<()> {
        let meta = self.auth.meta()?;
        let (page_id, token) = self.auth.token_facebook().await?;
        let fb = |e| AppError::plataforma(Platform::Facebook, e);
        let lv = meta
            .criar_live(
                &token,
                &page_id,
                &live.title,
                &live.description,
                live.scheduled_at,
                agora(),
            )
            .await
            .map_err(fb)?;
        let (servidor, chave) = separar_url_ingestao(&lv.secure_stream_url).ok_or_else(|| {
            AppError::Interno(anyhow::anyhow!(
                "secure_stream_url inesperada: {}",
                lv.secure_stream_url
            ))
        })?;
        repo::atualizar_target(
            &self.db,
            t.id,
            TargetStatus::Ready,
            Some(&servidor),
            Some(&chave),
            Some(&lv.id),
            None,
        )
        .await?;
        repo::evento(&self.db, &live.id, "facebook_pronto", Some(&lv.id)).await;
        Ok(())
    }

    /// Atualiza título/descrição/horário (e o destino do Instagram) e
    /// propaga para as plataformas já preparadas.
    pub async fn atualizar(&self, live_id: &str, a: AlteracaoLive) -> AppResult<LiveView> {
        let atual = repo::live(&self.db, live_id).await?;
        if matches!(live_status(&atual.status), LiveStatus::Ended) {
            return Err(AppError::Conflito("a live já foi encerrada".into()));
        }
        let title = a
            .title
            .map(|t| t.trim().to_string())
            .unwrap_or(atual.title.clone());
        let description = a
            .description
            .map(|d| d.trim().to_string())
            .unwrap_or(atual.description.clone());
        validar_texto(&title, &description)?;
        let scheduled_at = a.scheduled_at.map(trunc).or(atual.scheduled_at);
        let auto_publish = a.auto_publish.unwrap_or(atual.auto_publish);
        let privacy = a.privacy.unwrap_or(atual.privacy.clone());
        if !PRIVACIDADES.contains(&privacy.as_str()) {
            return Err(AppError::Validacao(
                "privacy deve ser public, unlisted ou private".into(),
            ));
        }
        if auto_publish && scheduled_at.is_none() {
            return Err(AppError::Validacao(
                "auto_publish precisa de scheduled_at".into(),
            ));
        }
        let destino_ig = match &a.instagram {
            Some(d) => Some(self.validar_instagram(d).await?),
            None => None,
        };
        sqlx::query(
            "UPDATE lives SET title = ?, description = ?, scheduled_at = ?, auto_publish = ?, \
             privacy = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&title)
        .bind(&description)
        .bind(scheduled_at)
        .bind(auto_publish)
        .bind(&privacy)
        .bind(agora())
        .bind(live_id)
        .execute(&self.db)
        .await?;
        if let Some((url, chave)) = destino_ig {
            sqlx::query(
                "INSERT INTO live_targets (live_id, platform, status, updated_at) \
                 VALUES (?, 'instagram', 'pending', ?) ON CONFLICT(live_id, platform) DO NOTHING",
            )
            .bind(live_id)
            .bind(agora())
            .execute(&self.db)
            .await?;
            self.gravar_instagram(live_id, &url, &chave).await?;
        }
        let mudou_texto = title != atual.title || description != atual.description;
        let mudou_hora = scheduled_at != atual.scheduled_at;
        let mudou_privacidade = privacy != atual.privacy;
        if mudou_texto || mudou_hora || mudou_privacidade {
            self.propagar(live_id, &title, &description, scheduled_at, &privacy)
                .await;
        }
        // Reavalia agendada × pronta se o horário mudou antes de liberar.
        if matches!(
            live_status(&atual.status),
            LiveStatus::Scheduled | LiveStatus::Ready
        ) {
            let novo = if scheduled_at.is_some_and(|d| d > agora()) {
                LiveStatus::Scheduled
            } else {
                LiveStatus::Ready
            };
            repo::definir_status(&self.db, live_id, novo, None).await?;
        }
        repo::evento(&self.db, live_id, "atualizada", None).await;
        repo::view(&self.db, live_id, false).await
    }

    /// Leva título/descrição/horário às plataformas. Falha aqui não desfaz a
    /// alteração local: fica registrada no destino.
    async fn propagar(
        &self,
        live_id: &str,
        title: &str,
        description: &str,
        scheduled_at: Option<DateTime<Utc>>,
        privacy: &str,
    ) {
        let Ok(alvos) = repo::targets(&self.db, live_id).await else {
            return;
        };
        for t in alvos {
            let Some(ext) = t.external_id.as_deref() else {
                continue;
            };
            let r: AppResult<()> = match t.plataforma() {
                Platform::Youtube => {
                    async {
                        let token = self.auth.token_youtube().await?;
                        let d = DadosTransmissao {
                            title,
                            description,
                            scheduled_at: scheduled_at.unwrap_or_else(agora),
                            privacy,
                        };
                        self.youtube
                            .atualizar_transmissao(&token, ext, &d)
                            .await
                            .map_err(|e| AppError::plataforma(Platform::Youtube, e))
                    }
                    .await
                }
                Platform::Facebook => {
                    async {
                        let (_, token) = self.auth.token_facebook().await?;
                        self.auth
                            .meta()?
                            .atualizar_live(
                                &token,
                                ext,
                                &[("title", title), ("description", description)],
                            )
                            .await
                            .map_err(|e| AppError::plataforma(Platform::Facebook, e))
                    }
                    .await
                }
                Platform::Instagram => Ok(()),
            };
            if let Err(e) = r {
                let msg = format!("alteração não chegou à plataforma: {e}");
                tracing::warn!(live_id, plataforma = %t.plataforma(), "{msg}");
                let _ = sqlx::query("UPDATE live_targets SET last_error = ? WHERE id = ?")
                    .bind(&msg)
                    .bind(t.id)
                    .execute(&self.db)
                    .await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textos() {
        assert!(validar_texto("", "").is_err());
        assert!(validar_texto("   ", "").is_err());
        assert!(validar_texto(&"a".repeat(101), "").is_err());
        assert!(validar_texto(&"á".repeat(100), "").is_ok());
        assert!(validar_texto("Jornal <ao vivo>", "").is_err());
        assert!(validar_texto("Jornal", &"x".repeat(5001)).is_err());
        assert!(validar_texto("Jornal do Meio-Dia", "Edição de hoje").is_ok());
    }
}
