//! **SchedulerGoLiveAgent** — libera as lives (no horário, com `auto_publish`,
//! ou pelo comando manual `POST /api/lives/{id}/go-live`) e encerra.
//!
//! - YouTube: `liveBroadcasts.transition` → `live` / `complete`. Se o encoder
//!   ainda não manda sinal, o destino fica `waiting_signal` e o agente tenta
//!   de novo a cada rodada, por até `GOLIVE_RETRY_MINUTES`.
//! - Facebook: `status=LIVE_NOW` / `end_live_video=true`.
//! - Instagram: liberado pelo operador no Live Producer → destino `manual`.

use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::Duration;
use sqlx::SqlitePool;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::agents::auth_token::AuthTokenAgent;
use crate::agents::stream_metadata::StreamMetadataAgent;
use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::platforms::PlatformError;
use crate::repo;
use crate::util::agora;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origem {
    Manual,
    Agendado,
}

impl Origem {
    fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Agendado => "agendado",
        }
    }
}

#[derive(Clone)]
pub struct SchedulerGoLiveAgent {
    db: SqlitePool,
    cfg: Arc<Config>,
    auth: AuthTokenAgent,
    metadados: StreamMetadataAgent,
}

impl std::fmt::Debug for SchedulerGoLiveAgent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SchedulerGoLiveAgent")
            .finish_non_exhaustive()
    }
}

enum Resultado {
    NoAr,
    Manual,
    Aguardando(String),
    Falhou(String),
}

impl SchedulerGoLiveAgent {
    pub fn new(
        db: SqlitePool,
        cfg: Arc<Config>,
        auth: AuthTokenAgent,
        metadados: StreamMetadataAgent,
    ) -> Self {
        Self {
            db,
            cfg,
            auth,
            metadados,
        }
    }

    /// Libera a live. Só uma liberação por live: quem "pega" a live muda o
    /// estado para `starting` numa única instrução SQL.
    pub async fn ir_ao_vivo(&self, live_id: &str, origem: Origem) -> AppResult<LiveView> {
        let agora = agora();
        let pegou = sqlx::query(
            "UPDATE lives SET status = 'starting', golive_requested_at = ?, last_error = NULL, \
             updated_at = ? WHERE id = ? AND status IN ('scheduled', 'ready', 'error')",
        )
        .bind(agora)
        .bind(agora)
        .bind(live_id)
        .execute(&self.db)
        .await?
        .rows_affected()
            == 1;
        if !pegou {
            let l = repo::live(&self.db, live_id).await?;
            return Err(AppError::Conflito(format!(
                "a live não pode ser liberada no estado '{}'",
                l.status
            )));
        }
        repo::evento(&self.db, live_id, "liberacao", Some(origem.as_str())).await;
        tracing::info!(live_id, origem = origem.as_str(), "liberando live");
        // Destino que falhou na preparação ganha mais uma chance agora.
        let alvos = repo::targets(&self.db, live_id).await?;
        if alvos
            .iter()
            .any(|t| matches!(t.estado(), TargetStatus::Pending | TargetStatus::Error))
        {
            let _ = self.metadados.preparar(live_id).await;
        }
        self.liberar_destinos(live_id).await?;
        repo::view(&self.db, live_id, false).await
    }

    /// Tenta liberar os destinos ainda não no ar e consolida o estado da live.
    async fn liberar_destinos(&self, live_id: &str) -> AppResult<()> {
        let privacy = repo::live(&self.db, live_id).await?.privacy;
        let alvos = repo::targets(&self.db, live_id).await?;
        for t in &alvos {
            if !matches!(
                t.estado(),
                TargetStatus::Ready | TargetStatus::WaitingSignal
            ) {
                continue;
            }
            let r = self.liberar_um(t, &privacy).await;
            let (estado, erro) = match &r {
                Resultado::NoAr => (TargetStatus::Live, None),
                Resultado::Manual => (TargetStatus::Manual, None),
                Resultado::Aguardando(m) => (TargetStatus::WaitingSignal, Some(m.as_str())),
                Resultado::Falhou(m) => (TargetStatus::Error, Some(m.as_str())),
            };
            repo::atualizar_target(&self.db, t.id, estado, None, None, None, erro).await?;
            if let Resultado::Falhou(m) = &r {
                repo::evento(&self.db, live_id, "erro_liberacao", Some(m)).await;
            }
        }
        self.consolidar(live_id).await
    }

    async fn liberar_um(&self, t: &TargetRow, privacy: &str) -> Resultado {
        let Some(ext) = t.external_id.as_deref() else {
            return match t.plataforma() {
                Platform::Instagram => Resultado::Manual,
                _ => Resultado::Falhou("destino sem id na plataforma".into()),
            };
        };
        let r: AppResult<()> = match t.plataforma() {
            Platform::Instagram => return Resultado::Manual,
            Platform::Youtube => match self.auth.token_youtube().await {
                Ok(tok) => {
                    let yt = self.metadados.youtube();
                    // Garante a visibilidade escolhida antes de ir ao ar: uma
                    // transmissão pode ter ficado privada no YouTube Studio.
                    if let Err(e) = yt.definir_privacidade(&tok, ext, privacy).await {
                        let nome = match privacy {
                            "public" => "pública",
                            "unlisted" => "não listada",
                            _ => "privada",
                        };
                        let msg = format!("não deu para deixar a live {nome} no YouTube: {e}");
                        tracing::warn!(live_id = %t.live_id, "{msg}");
                        repo::evento(&self.db, &t.live_id, "aviso_privacidade", Some(&msg)).await;
                    }
                    yt.transicionar(&tok, ext, "live")
                        .await
                        .map_err(|e| AppError::plataforma(Platform::Youtube, e))
                }
                Err(e) => Err(e),
            },
            Platform::Facebook => match (self.auth.token_facebook().await, self.auth.meta()) {
                (Ok((_, tok)), Ok(meta)) => meta
                    .ir_ao_vivo(&tok, ext)
                    .await
                    .map_err(|e| AppError::plataforma(Platform::Facebook, e)),
                (Err(e), _) | (_, Err(e)) => Err(e),
            },
        };
        match r {
            Ok(()) => Resultado::NoAr,
            Err(AppError::Plataforma { erro, .. }) if erro.temporario() => {
                Resultado::Aguardando(erro.to_string())
            }
            Err(e) => Resultado::Falhou(e.to_string()),
        }
    }

    async fn consolidar(&self, live_id: &str) -> AppResult<()> {
        let antes = live_status(&repo::live(&self.db, live_id).await?.status);
        let alvos = repo::targets(&self.db, live_id).await?;
        let estados: Vec<_> = alvos.iter().map(TargetRow::estado).collect();
        let novo = consolidar_status_no_ar(&estados);
        let erro = (novo == LiveStatus::Error).then(|| {
            alvos
                .iter()
                .filter_map(|t| t.last_error.clone())
                .collect::<Vec<_>>()
                .join(" | ")
        });
        repo::definir_status(&self.db, live_id, novo, erro.as_deref()).await?;
        if novo == LiveStatus::Live && antes != LiveStatus::Live {
            repo::evento(&self.db, live_id, "no_ar", None).await;
        }
        Ok(())
    }

    /// Encerra a live em todas as plataformas. Erros das plataformas ficam
    /// registrados no destino, mas a live é encerrada de qualquer jeito.
    pub async fn encerrar(&self, live_id: &str) -> AppResult<LiveView> {
        let l = repo::live(&self.db, live_id).await?;
        if live_status(&l.status) == LiveStatus::Ended {
            return Err(AppError::Conflito("a live já foi encerrada".into()));
        }
        let estava_no_ar = l.went_live_at.is_some();
        for t in repo::targets(&self.db, live_id).await? {
            if t.estado() == TargetStatus::Ended {
                continue;
            }
            let erro = match (t.plataforma(), t.external_id.as_deref()) {
                (Platform::Youtube, Some(ext)) => match self.auth.token_youtube().await {
                    Ok(tok) => self
                        .metadados
                        .youtube()
                        .transicionar(&tok, ext, "complete")
                        .await
                        .err()
                        // Broadcast que nunca entrou no ar não pode ir para
                        // "complete": isso não é erro de encerramento.
                        .filter(|e| !(matches!(e, PlatformError::SemSinal(_)) && !estava_no_ar))
                        .map(|e| e.to_string()),
                    Err(e) => Some(e.to_string()),
                },
                (Platform::Facebook, Some(ext)) => {
                    match (self.auth.token_facebook().await, self.auth.meta()) {
                        (Ok((_, tok)), Ok(meta)) => {
                            meta.encerrar(&tok, ext).await.err().map(|e| e.to_string())
                        }
                        (Err(e), _) | (_, Err(e)) => Some(e.to_string()),
                    }
                }
                _ => None,
            };
            sqlx::query(
                "UPDATE live_targets SET status = 'ended', last_error = COALESCE(?, last_error), \
                 updated_at = ? WHERE id = ?",
            )
            .bind(erro.as_deref())
            .bind(agora())
            .bind(t.id)
            .execute(&self.db)
            .await?;
        }
        repo::definir_status(&self.db, live_id, LiveStatus::Ended, None).await?;
        repo::evento(&self.db, live_id, "encerrada", None).await;
        tracing::info!(live_id, "live encerrada");
        repo::view(&self.db, live_id, false).await
    }

    /// Uma rodada do agente: liberações automáticas vencidas e novas
    /// tentativas dos destinos aguardando sinal. Devolve quantas lives tratou.
    pub async fn rodada(&self) -> AppResult<usize> {
        // Programas semanais: cria a live da próxima ocorrência com antecedência.
        if let Err(e) = super::recorrencia::gerar(&self.db, &self.cfg, &self.metadados).await {
            tracing::warn!(erro = %e, "programas semanais: falha ao gerar ocorrências");
        }
        let agora = agora();
        let limite = agora + Duration::seconds(self.cfg.golive_lead_secs);
        let vencidas: Vec<(String,)> = sqlx::query_as(
            "SELECT id FROM lives WHERE auto_publish = 1 AND status IN ('scheduled', 'ready') \
             AND scheduled_at IS NOT NULL AND scheduled_at <= ? ORDER BY scheduled_at",
        )
        .bind(limite)
        .fetch_all(&self.db)
        .await?;
        let mut tratadas = 0;
        for (id,) in vencidas {
            match self.ir_ao_vivo(&id, Origem::Agendado).await {
                Ok(_) => tratadas += 1,
                // Liberada manualmente no meio do caminho: tudo certo.
                Err(AppError::Conflito(_)) => {}
                Err(e) => tracing::warn!(live_id = %id, erro = %e, "liberação automática falhou"),
            }
        }

        // Agendada cujo horário passou sem auto_publish: vira "pronta".
        sqlx::query(
            "UPDATE lives SET status = 'ready', updated_at = ? WHERE status = 'scheduled' \
             AND auto_publish = 0 AND scheduled_at <= ?",
        )
        .bind(agora)
        .bind(agora)
        .execute(&self.db)
        .await?;

        let pendentes: Vec<(String, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as(
            "SELECT DISTINCT l.id, l.golive_requested_at FROM lives l \
             JOIN live_targets t ON t.live_id = l.id \
             WHERE l.status IN ('starting', 'live') AND t.status = 'waiting_signal'",
        )
        .fetch_all(&self.db)
        .await?;
        let janela = Duration::minutes(self.cfg.golive_retry_minutes);
        for (id, pedido) in pendentes {
            if pedido.is_some_and(|p| agora - p > janela) {
                sqlx::query(
                    "UPDATE live_targets SET status = 'error', updated_at = ?, last_error = \
                     'tempo esgotado aguardando o sinal do encoder' \
                     WHERE live_id = ? AND status = 'waiting_signal'",
                )
                .bind(agora)
                .bind(&id)
                .execute(&self.db)
                .await?;
                repo::evento(&self.db, &id, "tempo_esgotado", None).await;
                self.consolidar(&id).await?;
            } else {
                self.liberar_destinos(&id).await?;
            }
            tratadas += 1;
        }
        Ok(tratadas)
    }

    pub fn iniciar(self, mut parar: watch::Receiver<bool>) -> JoinHandle<()> {
        tokio::spawn(async move {
            let mut tick =
                tokio::time::interval(StdDuration::from_secs(self.cfg.scheduler_interval_secs));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            tracing::info!("SchedulerGoLiveAgent iniciado");
            loop {
                tokio::select! {
                    _ = tick.tick() => {
                        if let Err(e) = self.rodada().await {
                            tracing::warn!(erro = %e, "SchedulerGoLiveAgent: rodada falhou");
                        }
                    }
                    _ = parar.changed() => break,
                }
            }
            tracing::info!("SchedulerGoLiveAgent parado");
        })
    }
}
