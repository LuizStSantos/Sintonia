//! Programas que se repetem toda semana (ex.: "Jornal, seg a sex às 12:00").
//!
//! O operador cadastra uma vez os dias, a hora e as redes. A cada rodada do
//! [`SchedulerGoLiveAgent`](super::SchedulerGoLiveAgent), [`gerar`] cria a
//! live da **próxima** ocorrência quando ela entra na janela de antecedência
//! (`RECORRENCIA_ANTECEDENCIA_HORAS`, 24 h por padrão). Assim dá tempo de
//! mudar só o título e a descrição daquela live. A liberação no horário segue
//! o caminho normal (`auto_publish`).
//!
//! A hora é a do relógio local do computador/servidor (variável `TZ`).

use chrono::{DateTime, Datelike, Duration, Local, NaiveTime, TimeZone, Utc};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::agents::stream_metadata::{NovaLive, StreamMetadataAgent, validar_texto};
use crate::config::{Config, PRIVACIDADES};
use crate::error::{AppError, AppResult};
use crate::models::{Platform, RecorrenciaRow, RecorrenciaView};
use crate::repo;
use crate::util::agora;

pub const NOMES_DIAS: [&str; 7] = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];

/// "1,3,5" → [1, 3, 5] (só 1..=7, sem repetir, em ordem).
pub fn ler_dias(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = s
        .split(',')
        .filter_map(|d| d.trim().parse().ok())
        .filter(|d| (1..=7).contains(d))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn ler_hora(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

/// "seg, qua e sex às 12:00" / "todo dia às 12:00" / "seg a sex às 12:00".
pub fn descrever(dias: &[u8], hora: &str) -> String {
    let nomes: Vec<&str> = dias
        .iter()
        .map(|d| NOMES_DIAS[(*d as usize).saturating_sub(1).min(6)])
        .collect();
    let quando = match dias {
        [1, 2, 3, 4, 5, 6, 7] => "todo dia".to_string(),
        [1, 2, 3, 4, 5] => "seg a sex".to_string(),
        [6, 7] => "sáb e dom".to_string(),
        [unico] => [
            "toda segunda",
            "toda terça",
            "toda quarta",
            "toda quinta",
            "toda sexta",
            "todo sábado",
            "todo domingo",
        ][(*unico as usize).saturating_sub(1).min(6)]
        .to_string(),
        _ => match nomes.split_last() {
            Some((ultimo, resto)) if !resto.is_empty() => {
                format!("{} e {ultimo}", resto.join(", "))
            }
            _ => nomes.join(""),
        },
    };
    format!("{quando} às {hora}")
}

/// Próxima ocorrência **depois** de `agora`, no fuso de `agora`.
pub fn proxima<Tz: TimeZone>(
    dias: &[u8],
    hora: NaiveTime,
    agora: &DateTime<Tz>,
) -> Option<DateTime<Utc>> {
    let tz = agora.timezone();
    let hoje = agora.date_naive();
    (0..=7).find_map(|i| {
        let dia = hoje + Duration::days(i);
        if !dias.contains(&(dia.weekday().number_from_monday() as u8)) {
            return None;
        }
        // Horário que não existe (mudança de horário de verão): pula o dia.
        let quando = tz.from_local_datetime(&dia.and_time(hora)).earliest()?;
        (quando > *agora).then(|| quando.with_timezone(&Utc))
    })
}

pub fn montar_view(r: RecorrenciaRow) -> RecorrenciaView {
    let dias = ler_dias(&r.dias);
    let proxima = if r.ativo {
        ler_hora(&r.hora).and_then(|h| proxima(&dias, h, &Local::now()))
    } else {
        None
    };
    RecorrenciaView {
        platforms: r
            .platforms
            .split(',')
            .filter_map(|p| Platform::parse(p.trim()))
            .collect(),
        id: r.id,
        title: r.title,
        description: r.description,
        dias,
        hora: r.hora,
        auto_publish: r.auto_publish,
        privacy: r.privacy,
        ativo: r.ativo,
        last_error: r.last_error,
        proxima,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

/// Corpo de `POST /api/recorrencias`.
#[derive(Debug, Clone, Deserialize)]
pub struct NovaRecorrencia {
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub dias: Vec<u8>,
    pub hora: String,
    #[serde(default)]
    pub platforms: Option<Vec<Platform>>,
    #[serde(default = "sim")]
    pub auto_publish: bool,
    #[serde(default)]
    pub privacy: Option<String>,
}

fn sim() -> bool {
    true
}

/// Corpo de `PATCH /api/recorrencias/{id}` (tudo opcional).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AlteracaoRecorrencia {
    pub title: Option<String>,
    pub description: Option<String>,
    pub dias: Option<Vec<u8>>,
    pub hora: Option<String>,
    pub platforms: Option<Vec<Platform>>,
    pub auto_publish: Option<bool>,
    pub ativo: Option<bool>,
    /// Visibilidade no YouTube das próximas lives.
    pub privacy: Option<String>,
}

fn validar(r: &RecorrenciaRow) -> AppResult<()> {
    validar_texto(&r.title, &r.description)?;
    if ler_dias(&r.dias).is_empty() {
        return Err(AppError::Validacao(
            "escolha pelo menos um dia da semana".into(),
        ));
    }
    if ler_hora(&r.hora).is_none() {
        return Err(AppError::Validacao("hora inválida: use HH:MM".into()));
    }
    if r.platforms.is_empty() {
        return Err(AppError::Validacao(
            "escolha o YouTube, o Facebook ou os dois (o Instagram muda a chave a cada live)"
                .into(),
        ));
    }
    if !PRIVACIDADES.contains(&r.privacy.as_str()) {
        return Err(AppError::Validacao(
            "privacy deve ser public, unlisted ou private".into(),
        ));
    }
    Ok(())
}

fn juntar_dias(dias: &[u8]) -> String {
    let mut d = dias.to_vec();
    d.retain(|d| (1..=7).contains(d));
    d.sort_unstable();
    d.dedup();
    d.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
}

fn juntar_redes(p: &[Platform]) -> String {
    let mut v: Vec<&str> = Vec::new();
    for p in p {
        // Instagram fica de fora: a chave do Live Producer muda a cada live.
        if *p != Platform::Instagram && !v.contains(&p.as_str()) {
            v.push(p.as_str());
        }
    }
    v.join(",")
}

fn normalizar_hora(h: &str) -> String {
    ler_hora(h)
        .map(|t| t.format("%H:%M").to_string())
        .unwrap_or_else(|| h.trim().to_string())
}

pub async fn criar(
    db: &SqlitePool,
    cfg: &Config,
    n: NovaRecorrencia,
) -> AppResult<RecorrenciaView> {
    let agora = agora();
    let r = RecorrenciaRow {
        id: uuid::Uuid::new_v4().to_string(),
        title: n.title.trim().to_string(),
        description: n.description.trim().to_string(),
        dias: juntar_dias(&n.dias),
        hora: normalizar_hora(&n.hora),
        platforms: juntar_redes(
            &n.platforms
                .unwrap_or_else(|| vec![Platform::Youtube, Platform::Facebook]),
        ),
        auto_publish: n.auto_publish,
        privacy: n.privacy.unwrap_or_else(|| cfg.youtube_privacy.clone()),
        ativo: true,
        last_error: None,
        created_at: agora,
        updated_at: agora,
    };
    validar(&r)?;
    repo::salvar_recorrencia(db, &r).await?;
    tracing::info!(id = %r.id, "programa semanal criado: {}", descrever(&ler_dias(&r.dias), &r.hora));
    Ok(montar_view(r))
}

pub async fn alterar(
    db: &SqlitePool,
    id: &str,
    a: AlteracaoRecorrencia,
) -> AppResult<RecorrenciaView> {
    let mut r = repo::recorrencia(db, id).await?;
    let estava_ativo = r.ativo;
    if let Some(v) = a.title {
        r.title = v.trim().to_string();
    }
    if let Some(v) = a.description {
        r.description = v.trim().to_string();
    }
    if let Some(v) = a.dias {
        r.dias = juntar_dias(&v);
    }
    if let Some(v) = a.hora {
        r.hora = normalizar_hora(&v);
    }
    if let Some(v) = a.platforms {
        r.platforms = juntar_redes(&v);
    }
    if let Some(v) = a.auto_publish {
        r.auto_publish = v;
    }
    if let Some(v) = a.privacy {
        r.privacy = v;
    }
    if let Some(v) = a.ativo {
        r.ativo = v;
    }
    r.updated_at = agora();
    validar(&r)?;
    repo::salvar_recorrencia(db, &r).await?;
    if estava_ativo && !r.ativo {
        repo::desligar_ocorrencias_futuras(db, id).await?;
    }
    Ok(montar_view(r))
}

pub async fn apagar(db: &SqlitePool, id: &str) -> AppResult<()> {
    repo::desligar_ocorrencias_futuras(db, id).await?;
    repo::apagar_recorrencia(db, id).await
}

pub async fn listar(db: &SqlitePool) -> AppResult<Vec<RecorrenciaView>> {
    Ok(repo::recorrencias(db)
        .await?
        .into_iter()
        .map(montar_view)
        .collect())
}

/// Cria as lives das próximas ocorrências que entraram na janela de
/// antecedência. Devolve quantas criou.
pub async fn gerar(
    db: &SqlitePool,
    cfg: &Config,
    metadados: &StreamMetadataAgent,
) -> AppResult<usize> {
    gerar_em(db, cfg, metadados, &Local::now()).await
}

/// [`gerar`] com o "agora" informado (testes).
pub async fn gerar_em<Tz: TimeZone>(
    db: &SqlitePool,
    cfg: &Config,
    metadados: &StreamMetadataAgent,
    agora: &DateTime<Tz>,
) -> AppResult<usize> {
    let janela = Duration::hours(cfg.recorrencia_antecedencia_horas);
    let mut criadas = 0;
    for r in repo::recorrencias(db)
        .await?
        .into_iter()
        .filter(|r| r.ativo)
    {
        let dias = ler_dias(&r.dias);
        let Some(hora) = ler_hora(&r.hora) else {
            continue;
        };
        let Some(quando) = proxima(&dias, hora, agora) else {
            continue;
        };
        if quando - agora.with_timezone(&Utc) > janela
            || repo::ocorrencia_existe(db, &r.id, quando).await?
        {
            continue;
        }
        let nova = NovaLive {
            title: r.title.clone(),
            description: r.description.clone(),
            scheduled_at: Some(quando),
            auto_publish: r.auto_publish,
            privacy: Some(r.privacy.clone()),
            platforms: Some(
                r.platforms
                    .split(',')
                    .filter_map(|p| Platform::parse(p.trim()))
                    .collect(),
            ),
            instagram: None,
            ocorrencia: Some((r.id.clone(), quando)),
        };
        match metadados.criar(nova).await {
            Ok(v) => {
                criadas += 1;
                repo::marcar_erro_recorrencia(db, &r.id, None).await;
                tracing::info!(recorrencia = %r.id, live_id = %v.id, %quando, "live do programa semanal criada");
            }
            Err(e) => {
                tracing::warn!(recorrencia = %r.id, erro = %e, "não consegui criar a live do programa semanal");
                repo::marcar_erro_recorrencia(db, &r.id, Some(&e.to_string())).await;
            }
        }
    }
    Ok(criadas)
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::FixedOffset;

    fn brasilia(s: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(s).unwrap()
    }

    #[test]
    fn proxima_no_mesmo_dia_e_na_semana_seguinte() {
        let h = ler_hora("12:00").unwrap();
        // 2026-12-14 é segunda-feira.
        let agora = brasilia("2026-12-14T09:00:00-03:00");
        assert_eq!(
            proxima(&[1, 3, 5], h, &agora).unwrap(),
            brasilia("2026-12-14T15:00:00Z")
        );
        // Depois do horário de segunda: quarta.
        let agora = brasilia("2026-12-14T12:00:00-03:00");
        assert_eq!(
            proxima(&[1, 3, 5], h, &agora).unwrap(),
            brasilia("2026-12-16T15:00:00Z")
        );
        // Só segunda, já passou: segunda que vem.
        assert_eq!(
            proxima(&[1], h, &agora).unwrap(),
            brasilia("2026-12-21T15:00:00Z")
        );
        assert_eq!(proxima(&[], h, &agora), None);
    }

    #[test]
    fn dias_e_descricao() {
        assert_eq!(ler_dias("5, 1,1,9,3"), vec![1, 3, 5]);
        assert_eq!(descrever(&[1, 2, 3, 4, 5], "12:00"), "seg a sex às 12:00");
        assert_eq!(descrever(&[1, 3, 5], "20:30"), "seg, qua e sex às 20:30");
        assert_eq!(descrever(&[7], "09:00"), "todo domingo às 09:00");
        assert_eq!(
            descrever(&[1, 2, 3, 4, 5, 6, 7], "06:00"),
            "todo dia às 06:00"
        );
        assert_eq!(
            juntar_redes(&[Platform::Instagram, Platform::Facebook, Platform::Facebook]),
            "facebook"
        );
    }
}
