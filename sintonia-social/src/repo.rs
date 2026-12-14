//! Acesso ao banco (consultas SQL em um só lugar).

use chrono::{DateTime, Duration, Utc};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::util::agora;

// Macros (e não `const`) para montar SQL `&'static str` com `concat!`.
macro_rules! cols_live {
    () => {
        "id, title, description, status, scheduled_at, auto_publish, privacy, \
         golive_requested_at, went_live_at, ended_at, last_error, created_at, updated_at, \
         recorrencia_id"
    };
}
macro_rules! cols_target {
    () => {
        "id, live_id, platform, status, rtmp_url, stream_key, external_id, last_error, attempts, updated_at"
    };
}

pub async fn live(db: &SqlitePool, id: &str) -> AppResult<LiveRow> {
    sqlx::query_as::<_, LiveRow>(concat!("SELECT ", cols_live!(), " FROM lives WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::NaoEncontrado(format!("live {id}")))
}

pub async fn targets(db: &SqlitePool, live_id: &str) -> AppResult<Vec<TargetRow>> {
    Ok(sqlx::query_as::<_, TargetRow>(concat!(
        "SELECT ",
        cols_target!(),
        " FROM live_targets WHERE live_id = ? ORDER BY id"
    ))
    .bind(live_id)
    .fetch_all(db)
    .await?)
}

pub async fn view(db: &SqlitePool, id: &str, revelar: bool) -> AppResult<LiveView> {
    let l = live(db, id).await?;
    let t = targets(db, id).await?;
    Ok(montar_view(l, &t, revelar))
}

pub fn montar_view(l: LiveRow, t: &[TargetRow], revelar: bool) -> LiveView {
    LiveView {
        status: live_status(&l.status),
        id: l.id,
        title: l.title,
        description: l.description,
        scheduled_at: l.scheduled_at,
        auto_publish: l.auto_publish,
        privacy: l.privacy,
        golive_requested_at: l.golive_requested_at,
        went_live_at: l.went_live_at,
        ended_at: l.ended_at,
        last_error: l.last_error,
        created_at: l.created_at,
        updated_at: l.updated_at,
        targets: t.iter().map(|t| TargetView::de(t, revelar)).collect(),
        recorrencia_id: l.recorrencia_id,
    }
}

/// Lista as lives (mais recentes primeiro), opcionalmente filtrando o estado.
pub async fn listar(
    db: &SqlitePool,
    status: Option<&str>,
    limite: i64,
) -> AppResult<Vec<LiveView>> {
    let linhas = match status {
        Some(s) => sqlx::query_as::<_, LiveRow>(concat!(
            "SELECT ",
            cols_live!(),
            " FROM lives WHERE status = ? ORDER BY COALESCE(scheduled_at, created_at) DESC LIMIT ?"
        ))
        .bind(s)
        .bind(limite)
        .fetch_all(db)
        .await?,
        None => {
            sqlx::query_as::<_, LiveRow>(concat!(
                "SELECT ",
                cols_live!(),
                " FROM lives ORDER BY COALESCE(scheduled_at, created_at) DESC LIMIT ?"
            ))
            .bind(limite)
            .fetch_all(db)
            .await?
        }
    };
    let mut out = Vec::with_capacity(linhas.len());
    for l in linhas {
        let t = targets(db, &l.id).await?;
        out.push(montar_view(l, &t, false));
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub async fn inserir_live(
    db: &SqlitePool,
    id: &str,
    title: &str,
    description: &str,
    scheduled_at: Option<DateTime<Utc>>,
    auto_publish: bool,
    privacy: &str,
    plataformas: &[Platform],
    ocorrencia: Option<(&str, DateTime<Utc>)>,
) -> AppResult<()> {
    let agora = agora();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO lives (id, title, description, status, scheduled_at, auto_publish, privacy, \
         created_at, updated_at, recorrencia_id, ocorrencia_em) \
         VALUES (?, ?, ?, 'ready', ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(title)
    .bind(description)
    .bind(scheduled_at)
    .bind(auto_publish)
    .bind(privacy)
    .bind(agora)
    .bind(agora)
    .bind(ocorrencia.map(|(r, _)| r))
    .bind(ocorrencia.map(|(_, em)| em))
    .execute(&mut *tx)
    .await?;
    for p in plataformas {
        sqlx::query(
            "INSERT INTO live_targets (live_id, platform, status, updated_at) VALUES (?, ?, 'pending', ?)",
        )
        .bind(id)
        .bind(p.as_str())
        .bind(agora)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Atualiza um destino. Nunca mexe num destino já encerrado.
pub async fn atualizar_target(
    db: &SqlitePool,
    target_id: i64,
    status: TargetStatus,
    rtmp_url: Option<&str>,
    stream_key: Option<&str>,
    external_id: Option<&str>,
    last_error: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE live_targets SET status = ?, rtmp_url = COALESCE(?, rtmp_url), \
         stream_key = COALESCE(?, stream_key), external_id = COALESCE(?, external_id), \
         last_error = ?, attempts = attempts + 1, updated_at = ? \
         WHERE id = ? AND status <> 'ended'",
    )
    .bind(status.as_str())
    .bind(rtmp_url)
    .bind(stream_key)
    .bind(external_id)
    .bind(last_error)
    .bind(agora())
    .bind(target_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Grava o estado da live. Uma live encerrada não volta atrás.
pub async fn definir_status(
    db: &SqlitePool,
    id: &str,
    status: LiveStatus,
    last_error: Option<&str>,
) -> AppResult<()> {
    let agora = agora();
    let went_live = (status == LiveStatus::Live).then_some(agora);
    let ended = (status == LiveStatus::Ended).then_some(agora);
    sqlx::query(
        "UPDATE lives SET status = ?, last_error = ?, updated_at = ?, \
         went_live_at = COALESCE(went_live_at, ?), ended_at = COALESCE(ended_at, ?) \
         WHERE id = ? AND status <> 'ended'",
    )
    .bind(status.as_str())
    .bind(last_error)
    .bind(agora)
    .bind(went_live)
    .bind(ended)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn evento(db: &SqlitePool, live_id: &str, tipo: &str, detalhe: Option<&str>) {
    let r = sqlx::query("INSERT INTO live_events (live_id, at, kind, detail) VALUES (?, ?, ?, ?)")
        .bind(live_id)
        .bind(agora())
        .bind(tipo)
        .bind(detalhe)
        .execute(db)
        .await;
    if let Err(e) = r {
        tracing::warn!(erro = %e, live_id, tipo, "não consegui gravar o evento da live");
    }
}

/// Lives com destinos que o encoder deve conhecer agora.
pub async fn ativos_para_encoder(
    db: &SqlitePool,
    lookahead_min: i64,
) -> AppResult<Vec<EncoderLive>> {
    let limite = agora() + Duration::minutes(lookahead_min);
    let lives = sqlx::query_as::<_, LiveRow>(concat!(
        "SELECT ",
        cols_live!(),
        " FROM lives \
         WHERE status IN ('starting', 'live') \
            OR (status IN ('scheduled', 'ready') AND (scheduled_at IS NULL OR scheduled_at <= ?)) \
         ORDER BY CASE status WHEN 'live' THEN 0 WHEN 'starting' THEN 1 ELSE 2 END, \
                  COALESCE(scheduled_at, created_at)"
    ))
    .bind(limite)
    .fetch_all(db)
    .await?;
    let mut out = Vec::with_capacity(lives.len());
    for l in lives {
        let targets = targets(db, &l.id)
            .await?
            .into_iter()
            .filter(|t| {
                !matches!(
                    t.estado(),
                    TargetStatus::Pending | TargetStatus::Error | TargetStatus::Ended
                )
            })
            .filter_map(|t| {
                Some(EncoderTarget {
                    platform: t.plataforma(),
                    status: t.estado(),
                    rtmp_url: t.rtmp_url?,
                    stream_key: t.stream_key?,
                })
            })
            .collect();
        out.push(EncoderLive {
            status: live_status(&l.status),
            live_id: l.id,
            title: l.title,
            description: l.description,
            scheduled_at: l.scheduled_at,
            targets,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Tokens
// ---------------------------------------------------------------------------

pub async fn token(db: &SqlitePool, p: Platform) -> AppResult<Option<TokenRow>> {
    Ok(sqlx::query_as::<_, TokenRow>(
        "SELECT platform, access_token, refresh_token, scope, expires_at, user_access_token, \
         user_token_expires_at, account_id, account_name, last_refresh_at, last_error, updated_at \
         FROM oauth_tokens WHERE platform = ?",
    )
    .bind(p.as_str())
    .fetch_optional(db)
    .await?)
}

pub struct NovoToken<'a> {
    pub access_token: &'a str,
    pub refresh_token: Option<&'a str>,
    pub scope: Option<&'a str>,
    pub expires_at: Option<DateTime<Utc>>,
    pub user_access_token: Option<&'a str>,
    pub user_token_expires_at: Option<DateTime<Utc>>,
    pub account_id: Option<&'a str>,
    pub account_name: Option<&'a str>,
}

/// Salva o login. `refresh_token` ausente mantém o anterior (o Google só
/// manda o refresh_token na primeira autorização).
pub async fn salvar_token(db: &SqlitePool, p: Platform, t: NovoToken<'_>) -> AppResult<()> {
    let agora = agora();
    sqlx::query(
        "INSERT INTO oauth_tokens (platform, access_token, refresh_token, scope, expires_at, \
           user_access_token, user_token_expires_at, account_id, account_name, last_refresh_at, \
           last_error, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?) \
         ON CONFLICT(platform) DO UPDATE SET \
           access_token = excluded.access_token, \
           refresh_token = COALESCE(excluded.refresh_token, oauth_tokens.refresh_token), \
           scope = COALESCE(excluded.scope, oauth_tokens.scope), \
           expires_at = excluded.expires_at, \
           user_access_token = COALESCE(excluded.user_access_token, oauth_tokens.user_access_token), \
           user_token_expires_at = COALESCE(excluded.user_token_expires_at, oauth_tokens.user_token_expires_at), \
           account_id = COALESCE(excluded.account_id, oauth_tokens.account_id), \
           account_name = COALESCE(excluded.account_name, oauth_tokens.account_name), \
           last_refresh_at = excluded.last_refresh_at, last_error = NULL, \
           updated_at = excluded.updated_at",
    )
    .bind(p.as_str())
    .bind(t.access_token)
    .bind(t.refresh_token)
    .bind(t.scope)
    .bind(t.expires_at)
    .bind(t.user_access_token)
    .bind(t.user_token_expires_at)
    .bind(t.account_id)
    .bind(t.account_name)
    .bind(agora)
    .bind(agora)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn marcar_erro_token(db: &SqlitePool, p: Platform, erro: &str) -> AppResult<()> {
    sqlx::query("UPDATE oauth_tokens SET last_error = ?, updated_at = ? WHERE platform = ?")
        .bind(erro)
        .bind(agora())
        .bind(p.as_str())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn apagar_token(db: &SqlitePool, p: Platform) -> AppResult<()> {
    sqlx::query("DELETE FROM oauth_tokens WHERE platform = ?")
        .bind(p.as_str())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn salvar_state(db: &SqlitePool, state: &str, p: Platform) -> AppResult<()> {
    let agora = agora();
    // Limpa os vencidos (> 15 min) a cada novo pedido.
    sqlx::query("DELETE FROM oauth_states WHERE created_at < ?")
        .bind(agora - Duration::minutes(15))
        .execute(db)
        .await?;
    sqlx::query("INSERT INTO oauth_states (state, platform, created_at) VALUES (?, ?, ?)")
        .bind(state)
        .bind(p.as_str())
        .bind(agora)
        .execute(db)
        .await?;
    Ok(())
}

/// Consome o `state` (uso único). Falso se não existe, venceu ou é de outra plataforma.
pub async fn consumir_state(db: &SqlitePool, state: &str, p: Platform) -> AppResult<bool> {
    let r = sqlx::query(
        "DELETE FROM oauth_states WHERE state = ? AND platform = ? AND created_at >= ?",
    )
    .bind(state)
    .bind(p.as_str())
    .bind(agora() - Duration::minutes(15))
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

// ---------------------------------------------------------------------------
// Stream fixo do YouTube e conta do Instagram
// ---------------------------------------------------------------------------

pub async fn youtube_stream(db: &SqlitePool) -> AppResult<Option<YoutubeStreamRow>> {
    Ok(sqlx::query_as::<_, YoutubeStreamRow>(
        "SELECT stream_id, title, ingestion_address, rtmps_ingestion_address, stream_name, \
         created_at, updated_at FROM youtube_stream WHERE id = 1",
    )
    .fetch_optional(db)
    .await?)
}

pub async fn salvar_youtube_stream(
    db: &SqlitePool,
    stream_id: &str,
    title: &str,
    ingestion: &str,
    rtmps: Option<&str>,
    stream_name: &str,
) -> AppResult<()> {
    let agora = agora();
    sqlx::query(
        "INSERT INTO youtube_stream (id, stream_id, title, ingestion_address, rtmps_ingestion_address, \
           stream_name, created_at, updated_at) VALUES (1, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET stream_id = excluded.stream_id, title = excluded.title, \
           ingestion_address = excluded.ingestion_address, \
           rtmps_ingestion_address = excluded.rtmps_ingestion_address, \
           stream_name = excluded.stream_name, updated_at = excluded.updated_at",
    )
    .bind(stream_id)
    .bind(title)
    .bind(ingestion)
    .bind(rtmps)
    .bind(stream_name)
    .bind(agora)
    .bind(agora)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn instagram(db: &SqlitePool) -> AppResult<Option<InstagramAccount>> {
    Ok(sqlx::query_as::<_, InstagramAccount>(
        "SELECT username, account_type, live_enabled, confirmed_at FROM instagram_account WHERE id = 1",
    )
    .fetch_optional(db)
    .await?)
}

pub async fn salvar_instagram(
    db: &SqlitePool,
    username: &str,
    account_type: &str,
    live_enabled: bool,
) -> AppResult<()> {
    let agora = agora();
    let confirmado = live_enabled.then_some(agora);
    sqlx::query(
        "INSERT INTO instagram_account (id, username, account_type, live_enabled, confirmed_at, updated_at) \
         VALUES (1, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET username = excluded.username, \
         account_type = excluded.account_type, live_enabled = excluded.live_enabled, \
         confirmed_at = excluded.confirmed_at, updated_at = excluded.updated_at",
    )
    .bind(username)
    .bind(account_type)
    .bind(live_enabled)
    .bind(confirmado)
    .bind(agora)
    .execute(db)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Programas semanais (recorrências)
// ---------------------------------------------------------------------------

macro_rules! cols_rec {
    () => {
        "id, title, description, dias, hora, platforms, auto_publish, privacy, ativo, \
         last_error, created_at, updated_at"
    };
}

pub async fn recorrencias(db: &SqlitePool) -> AppResult<Vec<RecorrenciaRow>> {
    Ok(sqlx::query_as::<_, RecorrenciaRow>(concat!(
        "SELECT ",
        cols_rec!(),
        " FROM recorrencias ORDER BY hora, created_at"
    ))
    .fetch_all(db)
    .await?)
}

pub async fn recorrencia(db: &SqlitePool, id: &str) -> AppResult<RecorrenciaRow> {
    sqlx::query_as::<_, RecorrenciaRow>(concat!(
        "SELECT ",
        cols_rec!(),
        " FROM recorrencias WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::NaoEncontrado(format!("programa semanal {id}")))
}

/// Grava (insere ou substitui) um programa semanal.
pub async fn salvar_recorrencia(db: &SqlitePool, r: &RecorrenciaRow) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO recorrencias (id, title, description, dias, hora, platforms, auto_publish, \
         privacy, ativo, last_error, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, description = excluded.description, \
         dias = excluded.dias, hora = excluded.hora, platforms = excluded.platforms, \
         auto_publish = excluded.auto_publish, privacy = excluded.privacy, ativo = excluded.ativo, \
         last_error = excluded.last_error, updated_at = excluded.updated_at",
    )
    .bind(&r.id)
    .bind(&r.title)
    .bind(&r.description)
    .bind(&r.dias)
    .bind(&r.hora)
    .bind(&r.platforms)
    .bind(r.auto_publish)
    .bind(&r.privacy)
    .bind(r.ativo)
    .bind(&r.last_error)
    .bind(r.created_at)
    .bind(r.updated_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn marcar_erro_recorrencia(db: &SqlitePool, id: &str, erro: Option<&str>) {
    let r = sqlx::query("UPDATE recorrencias SET last_error = ? WHERE id = ?")
        .bind(erro)
        .bind(id)
        .execute(db)
        .await;
    if let Err(e) = r {
        tracing::warn!(erro = %e, id, "não consegui gravar o erro do programa semanal");
    }
}

pub async fn apagar_recorrencia(db: &SqlitePool, id: &str) -> AppResult<()> {
    let r = sqlx::query("DELETE FROM recorrencias WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NaoEncontrado(format!("programa semanal {id}")));
    }
    Ok(())
}

/// Já existe live para esta ocorrência?
pub async fn ocorrencia_existe(
    db: &SqlitePool,
    rec_id: &str,
    em: DateTime<Utc>,
) -> AppResult<bool> {
    let n: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM lives WHERE recorrencia_id = ? AND ocorrencia_em = ?")
            .bind(rec_id)
            .bind(em)
            .fetch_one(db)
            .await?;
    Ok(n.0 > 0)
}

/// Pausou ou apagou o programa: as ocorrências que ainda não começaram deixam
/// de entrar no ar sozinhas (ficam na lista para o operador decidir).
pub async fn desligar_ocorrencias_futuras(db: &SqlitePool, rec_id: &str) -> AppResult<u64> {
    let r = sqlx::query(
        "UPDATE lives SET auto_publish = 0, updated_at = ? WHERE recorrencia_id = ? \
         AND status IN ('scheduled', 'ready') AND auto_publish = 1",
    )
    .bind(agora())
    .bind(rec_id)
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}
