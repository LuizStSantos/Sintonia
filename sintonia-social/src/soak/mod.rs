//! **SoakTestAgent** — teste de estabilidade de longa duração (feature `soak`).
//!
//! Sobe o Sintonia Social inteiro (API + agentes) num banco descartável, com
//! as plataformas trocadas pelo [`Simulador`] (falhas e latência injetadas) e
//! as URLs de ingestão apontando para um **MediaMTX** de teste. Durante
//! `--minutos` repete, em paralelo:
//!
//! - ciclos completos: criar live → (re)preparar → liberar (manual ou no
//!   horário) → publicar no MediaMTX com ffmpeg (opcional) → encerrar;
//! - polling concorrente de `GET /api/encoder/active-targets`;
//! - renovação de tokens (tokens curtos + renovação forçada);
//! - saúde/caminhos do MediaMTX e derrubada proposital de conexões RTMP;
//! - rajadas de latência nas plataformas simuladas.
//!
//! A cada `--intervalo` grava métricas (p50/p95/p99, sucesso/erro, ciclos,
//! RSS/CPU) em `soak_metrics`; no fim escreve `relatorio.json` e
//! `relatorio.md` e devolve aprovado/reprovado.
//!
//! O MediaMTX NÃO é dependência da produção: só este modo fala com ele.

pub mod mediamtx;
pub mod metricas;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use anyhow::Context;
use chrono::Utc;
use clap::Args;
use reqwest::StatusCode;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::process::Command;
use tokio::sync::watch;

use crate::simulador::{SimConfig, Simulador};
use crate::state::AppState;
use crate::{Config, db, servir};
use mediamtx::{MediaMtx, caminho_de};
use metricas::{Classe, Metricas, Percentis, Processo};

#[derive(Debug, Clone, Args, Serialize)]
pub struct SoakArgs {
    /// Duração total (minutos; aceita fração, ex.: 0.5).
    #[arg(long, default_value_t = 30.0, env = "SOAK_MINUTOS")]
    pub minutos: f64,
    /// Ciclos de live rodando em paralelo.
    #[arg(long, default_value_t = 4)]
    pub concorrencia: usize,
    /// Clientes consultando /api/encoder/active-targets sem parar.
    #[arg(long, default_value_t = 4)]
    pub pollers: usize,
    /// Chance (0–1) de cada chamada às plataformas simuladas falhar.
    #[arg(long, default_value_t = 0.05)]
    pub taxa_falha: f64,
    /// Latência base das plataformas simuladas (ms, mín).
    #[arg(long, default_value_t = 5)]
    pub latencia_min_ms: u64,
    /// Latência base das plataformas simuladas (ms, máx).
    #[arg(long, default_value_t = 40)]
    pub latencia_max_ms: u64,
    /// Control API do MediaMTX. Vazio = soak sem MediaMTX.
    #[arg(
        long,
        default_value = "http://127.0.0.1:9997",
        env = "SOAK_MEDIAMTX_API"
    )]
    pub mediamtx_api: String,
    /// Base RTMP do MediaMTX (vira a URL de ingestão das plataformas simuladas).
    #[arg(
        long,
        default_value = "rtmp://127.0.0.1:1935",
        env = "SOAK_MEDIAMTX_RTMP"
    )]
    pub mediamtx_rtmp: String,
    /// Publica de verdade no MediaMTX com ffmpeg (precisa do ffmpeg no PATH).
    #[arg(long, default_value_t = false)]
    pub ffmpeg: bool,
    /// Derruba uma conexão RTMP no MediaMTX a cada N segundos (0 = nunca).
    #[arg(long, default_value_t = 45)]
    pub derrubar_rtmp_s: u64,
    /// Intervalo entre retratos de métricas (segundos).
    #[arg(long, default_value_t = 10)]
    pub intervalo: u64,
    /// Pasta de saída (banco descartável + relatórios).
    #[arg(long, default_value = "soak-saida")]
    pub saida: PathBuf,
    /// Máximo de erros inesperados (fração das requisições) para aprovar.
    #[arg(long, default_value_t = 0.001)]
    pub max_erros_inesperados: f64,
    /// Crescimento máximo de memória (%) entre o aquecimento e o fim.
    #[arg(long, default_value_t = 100.0)]
    pub max_crescimento_memoria_pct: f64,
    /// Disponibilidade mínima da API do MediaMTX (fração) para aprovar.
    #[arg(long, default_value_t = 0.95)]
    pub min_saude_mediamtx: f64,
}

impl Default for SoakArgs {
    fn default() -> Self {
        use clap::Parser;
        #[derive(Parser)]
        struct P {
            #[command(flatten)]
            a: SoakArgs,
        }
        P::parse_from(["soak"]).a
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Retrato {
    pub status: &'static str,
    pub run_id: String,
    pub decorrido_s: u64,
    pub ciclos: u64,
    pub requisicoes: u64,
    pub ok: u64,
    pub erros_plataforma: u64,
    pub erros_inesperados: u64,
    pub janela: Percentis,
    pub total: Percentis,
    pub rss_bytes: Option<u64>,
    pub cpu_percent: Option<f32>,
    pub mediamtx_ok: Option<bool>,
    pub mediamtx_paths: Option<u64>,
    pub renovacoes_token: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Relatorio {
    pub run_id: String,
    pub aprovado: bool,
    pub motivos: Vec<String>,
    pub inicio: chrono::DateTime<Utc>,
    pub fim: chrono::DateTime<Utc>,
    pub duracao_s: u64,
    pub config: SoakArgs,
    pub ciclos: u64,
    pub requisicoes: u64,
    pub ok: u64,
    pub erros_plataforma: u64,
    pub erros_inesperados: u64,
    pub taxa_erros_inesperados: f64,
    pub latencia: Percentis,
    pub rss_inicial: Option<u64>,
    pub rss_final: Option<u64>,
    pub rss_pico: Option<u64>,
    pub crescimento_memoria_pct: Option<f64>,
    pub mediamtx_ok: u64,
    pub mediamtx_falhas: u64,
    pub publicacoes_ok: u64,
    pub publicacoes_falhas: u64,
    pub conexoes_derrubadas: u64,
    pub renovacoes_token: u64,
    pub chamadas_plataformas: std::collections::BTreeMap<String, u64>,
    pub ultimos_erros: Vec<String>,
}

/// Contexto compartilhado entre as tarefas do soak.
#[derive(Debug, Clone)]
pub struct SoakTestAgent {
    args: Arc<SoakArgs>,
    base: String,
    admin: String,
    encoder: String,
    http: reqwest::Client,
    pub metricas: Arc<Metricas>,
    mtx: Option<MediaMtx>,
    ffmpeg: bool,
    fim: Instant,
}

/// Resposta de uma chamada à API, já classificada.
struct Resp {
    status: StatusCode,
    corpo: Value,
}

impl SoakTestAgent {
    fn acabou(&self) -> bool {
        Instant::now() >= self.fim
    }

    /// Chama a API, mede e classifica. `esperados` = status aceitos como OK.
    async fn chamar(
        &self,
        metodo: reqwest::Method,
        caminho: &str,
        corpo: Option<Value>,
        esperados: &[StatusCode],
        encoder: bool,
    ) -> Option<Resp> {
        let mut req = self
            .http
            .request(metodo.clone(), format!("{}{caminho}", self.base));
        req = if encoder {
            req.header("X-API-Key", &self.encoder)
        } else {
            req.bearer_auth(&self.admin)
        };
        if let Some(c) = corpo {
            req = req.json(&c);
        }
        let t0 = Instant::now();
        let r = req.send().await;
        let dur = t0.elapsed();
        match r {
            Err(e) => {
                self.metricas.registrar(dur, Classe::Inesperado, || {
                    format!("{metodo} {caminho}: {e}")
                });
                None
            }
            Ok(r) => {
                let status = r.status();
                let corpo: Value = r.json().await.unwrap_or(Value::Null);
                let classe = if esperados.contains(&status) {
                    Classe::Ok
                } else if status == StatusCode::BAD_GATEWAY && corpo["erro"] == "falha_plataforma" {
                    Classe::Plataforma
                } else {
                    Classe::Inesperado
                };
                self.metricas.registrar(dur, classe, || {
                    format!("{metodo} {caminho}: HTTP {status} {corpo}")
                });
                Some(Resp { status, corpo })
            }
        }
    }

    /// Um ciclo completo de live.
    async fn ciclo(&self, n: u64) {
        use reqwest::Method as M;
        let agendada = n.is_multiple_of(3);
        let mut corpo = json!({
            "title": format!("Soak #{n} — Sintonia Social"),
            "description": "Ciclo do teste soak (dados fictícios).",
            "platforms": ["youtube", "facebook"],
            "privacy": "unlisted",
        });
        if agendada {
            corpo["scheduled_at"] = json!((Utc::now() + chrono::Duration::seconds(2)).to_rfc3339());
            corpo["auto_publish"] = json!(true);
        }
        if n.is_multiple_of(4) {
            corpo["instagram"] = json!({
                "rtmp_url": format!("{}/instagram", self.args.mediamtx_rtmp.trim_end_matches('/')),
                "stream_key": format!("ig-soak-{n}-{}", uuid::Uuid::new_v4().simple()),
            });
        }
        let Some(r) = self
            .chamar(
                M::POST,
                "/api/lives",
                Some(corpo),
                &[StatusCode::CREATED],
                false,
            )
            .await
        else {
            return;
        };
        let Some(id) = r.corpo["id"].as_str().map(str::to_string) else {
            return;
        };

        // Destino com erro (falha injetada): refaz a preparação.
        let mut live = r.corpo;
        for _ in 0..3 {
            let com_erro = live["targets"]
                .as_array()
                .is_some_and(|ts| ts.iter().any(|t| t["status"] == "error"));
            if !com_erro {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
            match self
                .chamar(
                    M::POST,
                    &format!("/api/lives/{id}/prepare"),
                    None,
                    &[StatusCode::OK],
                    false,
                )
                .await
            {
                Some(r) if r.status == StatusCode::OK => live = r.corpo,
                _ => break,
            }
        }

        // Encoder de teste publicando no destino do Facebook (caminho único).
        let mut publicacao = None;
        if self.ffmpeg {
            let alvo = live["targets"].as_array().and_then(|ts| {
                ts.iter()
                    .find(|t| t["platform"] == "facebook" && t["status"] == "ready")
            });
            if let Some(t) = alvo {
                publicacao = self
                    .publicar(&id, t["platform"].as_str().unwrap_or_default())
                    .await;
            }
        }

        if agendada {
            // O SchedulerGoLiveAgent libera sozinho no horário.
            let limite = Instant::now() + Duration::from_secs(20);
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let Some(r) = self
                    .chamar(
                        M::GET,
                        &format!("/api/lives/{id}"),
                        None,
                        &[StatusCode::OK],
                        false,
                    )
                    .await
                else {
                    break;
                };
                let st = r.corpo["status"].as_str().unwrap_or_default().to_string();
                if st != "scheduled" && st != "ready" {
                    break;
                }
                if Instant::now() > limite {
                    self.metricas
                        .registrar(Duration::ZERO, Classe::Inesperado, || {
                            format!("live {id} agendada não foi liberada em 20 s (status {st})")
                        });
                    break;
                }
            }
        } else {
            self.chamar(
                M::POST,
                &format!("/api/lives/{id}/go-live"),
                None,
                &[StatusCode::OK],
                false,
            )
            .await;
        }

        // No ar por alguns segundos, com o encoder enxergando a live.
        tokio::time::sleep(Duration::from_millis(fastrand::u64(800..2500))).await;
        if let Some(r) = self
            .chamar(
                reqwest::Method::GET,
                "/api/encoder/active-targets",
                None,
                &[StatusCode::OK],
                true,
            )
            .await
        {
            let lista = r.corpo["lives"].as_array().cloned().unwrap_or_default();
            let viu = lista.iter().any(|l| l["live_id"] == id.as_str());
            let st = live["status"].as_str().unwrap_or_default();
            if !viu && st != "error" {
                // Pode ter virado "error" por falha injetada em todos os destinos.
                let atual = self
                    .chamar(
                        M::GET,
                        &format!("/api/lives/{id}"),
                        None,
                        &[StatusCode::OK],
                        false,
                    )
                    .await
                    .map(|r| r.corpo["status"].as_str().unwrap_or_default().to_string());
                if atual.as_deref() != Some("error") {
                    self.metricas
                        .registrar(Duration::ZERO, Classe::Inesperado, || {
                            format!("live {id} ({atual:?}) não apareceu em active-targets")
                        });
                }
            }
        }

        if let Some((caminho, filho)) = publicacao {
            self.conferir_publicacao(&caminho).await;
            // Encerra o encoder de teste (kill_on_drop) antes de encerrar a live.
            filho.abort();
            let _ = filho.await;
        }

        let fim = self
            .chamar(
                M::POST,
                &format!("/api/lives/{id}/end"),
                None,
                &[StatusCode::OK],
                false,
            )
            .await;
        if fim.as_ref().is_some_and(|r| r.corpo["status"] != "ended") {
            self.metricas
                .registrar(Duration::ZERO, Classe::Inesperado, || {
                    format!("live {id} não ficou 'ended' após /end")
                });
        }
        self.metricas.ciclos.fetch_add(1, Ordering::Relaxed);
    }

    /// Lança o ffmpeg publicando barras+tom no destino (como o encoder faz
    /// antes da liberação: o YouTube só libera com sinal chegando). Devolve o
    /// caminho no MediaMTX e a tarefa que espera o ffmpeg terminar.
    async fn publicar(
        &self,
        live_id: &str,
        plataforma: &str,
    ) -> Option<(String, tokio::task::JoinHandle<()>)> {
        // A chave completa só sai em active-targets.
        let r = self
            .chamar(
                reqwest::Method::GET,
                "/api/encoder/active-targets",
                None,
                &[StatusCode::OK],
                true,
            )
            .await?;
        let t = r.corpo["lives"]
            .as_array()?
            .iter()
            .find(|l| l["live_id"] == live_id)?["targets"]
            .as_array()?
            .iter()
            .find(|t| t["platform"] == plataforma)?
            .clone();
        let servidor = t["rtmp_url"].as_str()?.to_string();
        let chave = t["stream_key"].as_str()?.to_string();
        let caminho = caminho_de(&servidor, &chave)?;
        let destino = format!("{servidor}{chave}");
        let filho = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-re"])
            .args(["-f", "lavfi", "-i", "testsrc2=size=640x360:rate=25"])
            .args(["-f", "lavfi", "-i", "sine=frequency=1000:sample_rate=48000"])
            .args([
                // Teto de segurança; a tarefa é abortada (e o ffmpeg morto)
                // logo depois da conferência no MediaMTX.
                "-t",
                "60",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
            ])
            .args([
                "-pix_fmt", "yuv420p", "-g", "50", "-c:a", "aac", "-b:a", "96k", "-f", "flv",
            ])
            .arg(&destino)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn();
        match filho {
            Ok(mut f) => Some((
                caminho,
                tokio::spawn(async move {
                    let _ = f.wait().await;
                }),
            )),
            Err(e) => {
                self.metricas
                    .publicacoes_falhas
                    .fetch_add(1, Ordering::Relaxed);
                tracing::warn!("soak: não consegui iniciar o ffmpeg: {e}");
                None
            }
        }
    }

    async fn conferir_publicacao(&self, caminho: &str) {
        let Some(mtx) = &self.mtx else { return };
        for _ in 0..12 {
            if mtx.caminho_pronto(caminho).await {
                self.metricas.publicacoes_ok.fetch_add(1, Ordering::Relaxed);
                return;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        // Pode ter sido derrubada de propósito; conta, mas não reprova sozinho.
        self.metricas
            .publicacoes_falhas
            .fetch_add(1, Ordering::Relaxed);
    }

    async fn poller(&self) {
        while !self.acabou() {
            if let Some(r) = self
                .chamar(
                    reqwest::Method::GET,
                    "/api/encoder/active-targets",
                    None,
                    &[StatusCode::OK],
                    true,
                )
                .await
            {
                let invalido = r.corpo["lives"].as_array().is_none_or(|ls| {
                    ls.iter()
                        .flat_map(|l| l["targets"].as_array().cloned().unwrap_or_default())
                        .any(|t| {
                            t["rtmp_url"].as_str().is_none_or(str::is_empty)
                                || t["stream_key"].as_str().is_none_or(str::is_empty)
                        })
                });
                if invalido {
                    self.metricas
                        .registrar(Duration::ZERO, Classe::Inesperado, || {
                            format!("active-targets com destino sem URL/chave: {}", r.corpo)
                        });
                }
            }
            tokio::time::sleep(Duration::from_millis(fastrand::u64(100..300))).await;
        }
    }

    async fn trabalhador(&self, inicio: u64, passo: u64) {
        let mut n = inicio;
        while !self.acabou() {
            self.ciclo(n).await;
            n += passo;
        }
    }
}

/// Conecta YouTube e Facebook passando pelos callbacks reais do OAuth.
async fn conectar_plataformas(ag: &SoakTestAgent) -> anyhow::Result<()> {
    for p in ["youtube", "facebook"] {
        let r = ag
            .http
            .post(format!("{}/api/auth/{p}/url", ag.base))
            .bearer_auth(&ag.admin)
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        let url = url::Url::parse(r["url"].as_str().context("url do OAuth")?)?;
        let state = url
            .query_pairs()
            .find(|(k, _)| k == "state")
            .context("state")?
            .1
            .to_string();
        let r = ag
            .http
            .get(format!("{}/oauth/{p}/callback", ag.base))
            .query(&[("code", "sim-soak"), ("state", state.as_str())])
            .send()
            .await?;
        anyhow::ensure!(
            r.status().is_success(),
            "callback do {p} falhou: {}",
            r.text().await?
        );
    }
    let r = ag
        .http
        .put(format!("{}/api/instagram/conta", ag.base))
        .bearer_auth(&ag.admin)
        .json(
            &json!({"username": "sintonia.soak", "account_type": "business", "live_enabled": true}),
        )
        .send()
        .await?;
    anyhow::ensure!(
        r.status().is_success(),
        "conta do Instagram: {}",
        r.status()
    );
    Ok(())
}

/// Roda o soak completo e devolve o relatório (também gravado em disco e no banco).
pub async fn executar(args: SoakArgs) -> anyhow::Result<Relatorio> {
    std::fs::create_dir_all(&args.saida)?;
    let banco = args.saida.join("soak.db");
    for sufixo in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{sufixo}", banco.display()));
    }
    let run_id = uuid::Uuid::new_v4().to_string();
    let inicio = Utc::now();
    let duracao = Duration::from_secs_f64((args.minutos * 60.0).max(5.0));
    tracing::info!(?duracao, "soak: iniciando ({})", run_id);

    // Plataformas simuladas → URLs de ingestão no MediaMTX.
    // Falhas injetadas só depois de conectar as contas (o preparo não é o teste).
    let sim = Simulador::new(SimConfig {
        taxa_falha: 0.0,
        latencia_ms: (args.latencia_min_ms, args.latencia_max_ms),
        rtmp_base: args.mediamtx_rtmp.clone(),
        token_expira_em_s: 30,
        transicoes_sem_sinal: 0,
    });
    let (end_sim, _h_sim) = sim.iniciar().await?;

    // Sintonia Social real, com agentes rápidos.
    let admin = uuid::Uuid::new_v4().simple().to_string();
    let encoder = uuid::Uuid::new_v4().simple().to_string();
    let mut cfg = Config::base(admin.clone(), encoder.clone());
    Simulador::configurar(&mut cfg, end_sim);
    cfg.database_url = format!(
        "sqlite://{}",
        banco.display().to_string().replace('\\', "/")
    );
    cfg.scheduler_interval_secs = 1;
    cfg.token_refresh_interval_secs = 2;
    cfg.token_refresh_margin_secs = 10;
    cfg.golive_retry_minutes = 1;
    cfg.instagram_allow_insecure_rtmp = true;
    let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let end = ouvinte.local_addr()?;
    cfg.public_base_url = format!("http://{end}");
    cfg.bind_addr = end;
    let pool = db::conectar(&cfg.database_url).await?;
    let state = AppState::new(pool.clone(), cfg);
    let painel = state.soak.clone();
    let auth = state.auth.clone();
    let (tx_parar, rx_parar) = watch::channel(false);
    let servidor = tokio::spawn(servir(state, ouvinte, rx_parar));

    let mtx = (!args.mediamtx_api.trim().is_empty()).then(|| MediaMtx::new(&args.mediamtx_api));
    if let Some(m) = &mtx {
        m.saude().await.with_context(|| {
            format!(
                "MediaMTX não respondeu em {} (rode soak/mediamtx.sh)",
                args.mediamtx_api
            )
        })?;
    }
    let ffmpeg = args.ffmpeg
        && mtx.is_some()
        && Command::new("ffmpeg")
            .arg("-version")
            .output()
            .await
            .is_ok_and(|o| o.status.success());
    if args.ffmpeg && !ffmpeg {
        tracing::warn!(
            "soak: --ffmpeg pedido, mas ffmpeg/MediaMTX indisponível; seguindo sem publicar"
        );
    }

    let ag = SoakTestAgent {
        args: Arc::new(args.clone()),
        base: format!("http://{end}"),
        admin,
        encoder,
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?,
        metricas: Arc::default(),
        mtx: mtx.clone(),
        ffmpeg,
        fim: Instant::now() + duracao,
    };
    conectar_plataformas(&ag).await?;
    sim.definir_falhas(
        args.taxa_falha,
        (args.latencia_min_ms, args.latencia_max_ms),
    );

    sqlx::query(
        "INSERT INTO soak_runs (id, started_at, status, config_json) VALUES (?, ?, 'running', ?)",
    )
    .bind(&run_id)
    .bind(inicio)
    .bind(serde_json::to_string(&args)?)
    .execute(&pool)
    .await?;

    let mut tarefas = Vec::new();
    // Tarefas periódicas (dormem muito): abortadas no fim, sem esperar.
    let mut auxiliares = Vec::new();
    let c = args.concorrencia.max(1) as u64;
    for i in 0..c {
        let a = ag.clone();
        tarefas.push(tokio::spawn(async move { a.trabalhador(i + 1, c).await }));
    }
    for _ in 0..args.pollers {
        let a = ag.clone();
        tarefas.push(tokio::spawn(async move { a.poller().await }));
    }

    // Renovação forçada de token a cada 20 s (além da automática do agente).
    {
        let a = ag.clone();
        auxiliares.push(tokio::spawn(async move {
            while !a.acabou() {
                tokio::time::sleep(Duration::from_secs(20)).await;
                a.chamar(
                    reqwest::Method::POST,
                    "/api/auth/youtube/refresh",
                    None,
                    &[StatusCode::OK],
                    false,
                )
                .await;
            }
        }));
    }
    // Rajadas de latência: 10 s a cada minuto.
    {
        let a = ag.clone();
        let s = sim.clone();
        let (taxa, base) = (
            args.taxa_falha,
            (args.latencia_min_ms, args.latencia_max_ms),
        );
        auxiliares.push(tokio::spawn(async move {
            while !a.acabou() {
                tokio::time::sleep(Duration::from_secs(50)).await;
                tracing::info!("soak: rajada de latência (200–900 ms)");
                s.definir_falhas(taxa, (200, 900));
                tokio::time::sleep(Duration::from_secs(10)).await;
                s.definir_falhas(taxa, base);
            }
        }));
    }
    // Saúde do MediaMTX e derrubada de conexões RTMP.
    if let Some(m) = mtx.clone() {
        let a = ag.clone();
        let derrubar = args.derrubar_rtmp_s;
        auxiliares.push(tokio::spawn(async move {
            let mut ultimo_kick = Instant::now();
            while !a.acabou() {
                match m.saude().await {
                    Ok(_) => a.metricas.mediamtx_ok.fetch_add(1, Ordering::Relaxed),
                    Err(e) => {
                        tracing::warn!("soak: MediaMTX sem resposta: {e}");
                        a.metricas.mediamtx_falhas.fetch_add(1, Ordering::Relaxed)
                    }
                };
                if derrubar > 0 && ultimo_kick.elapsed() >= Duration::from_secs(derrubar) {
                    ultimo_kick = Instant::now();
                    if let Ok(true) = m.derrubar_uma_conexao_rtmp().await {
                        a.metricas.kicks.fetch_add(1, Ordering::Relaxed);
                        tracing::info!("soak: conexão RTMP derrubada de propósito");
                    }
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }));
    }

    // Retratos periódicos.
    let mut proc_ = Processo::new();
    let t0 = Instant::now();
    let mut rss_aquecido: Option<u64> = None;
    let mut rss_pico: Option<u64> = None;
    let mut rss_final: Option<u64> = None;
    let intervalo = Duration::from_secs(args.intervalo.max(1));
    loop {
        let restante = ag.fim.saturating_duration_since(Instant::now());
        tokio::time::sleep(intervalo.min(restante.max(Duration::from_millis(50)))).await;
        let terminou = ag.acabou();
        let (rss, cpu) = proc_.medir();
        if let Some(r) = rss {
            rss_pico = Some(rss_pico.map_or(r, |p| p.max(r)));
            rss_final = Some(r);
            // Base de memória: primeiro retrato depois de 10% do tempo (aquecimento).
            if rss_aquecido.is_none() && t0.elapsed() >= duracao / 10 {
                rss_aquecido = Some(r);
            }
        }
        let (mtx_ok, mtx_paths) = match &mtx {
            Some(m) => match m.saude().await {
                Ok(n) => (Some(true), Some(n)),
                Err(_) => (Some(false), None),
            },
            None => (None, None),
        };
        let m = &ag.metricas;
        let retrato = Retrato {
            status: if terminou { "finishing" } else { "running" },
            run_id: run_id.clone(),
            decorrido_s: t0.elapsed().as_secs(),
            ciclos: m.n(&m.ciclos),
            requisicoes: m.n(&m.requisicoes),
            ok: m.n(&m.ok),
            erros_plataforma: m.n(&m.erros_plataforma),
            erros_inesperados: m.n(&m.erros_inesperados),
            janela: m.fechar_janela(),
            total: m.total(),
            rss_bytes: rss,
            cpu_percent: cpu,
            mediamtx_ok: mtx_ok,
            mediamtx_paths: mtx_paths,
            renovacoes_token: auth.renovacoes(),
        };
        tracing::info!(
            "soak {}s: ciclos={} req={} ok={} plat={} inesp={} p95={:.1}ms rss={}MB",
            retrato.decorrido_s,
            retrato.ciclos,
            retrato.requisicoes,
            retrato.ok,
            retrato.erros_plataforma,
            retrato.erros_inesperados,
            retrato.janela.p95_ms,
            retrato.rss_bytes.unwrap_or(0) / 1_048_576
        );
        gravar_retrato(&pool, &retrato).await;
        *painel.write().await = Some(serde_json::to_value(&retrato)?);
        if terminou {
            break;
        }
    }
    for t in auxiliares {
        t.abort();
    }
    for t in tarefas {
        let _ = tokio::time::timeout(Duration::from_secs(60), t).await;
    }

    // Servidor ainda saudável no fim?
    let saude_final = ag
        .http
        .get(format!("{}/health", ag.base))
        .send()
        .await
        .is_ok_and(|r| r.status().is_success());

    let m = &ag.metricas;
    let requisicoes = m.n(&m.requisicoes);
    let inesperados = m.n(&m.erros_inesperados);
    let taxa = if requisicoes == 0 {
        1.0
    } else {
        inesperados as f64 / requisicoes as f64
    };
    let crescimento = match (rss_aquecido, rss_final) {
        (Some(a), Some(f)) if a > 0 => Some((f as f64 - a as f64) / a as f64 * 100.0),
        _ => None,
    };
    let mut motivos = Vec::new();
    if m.n(&m.ciclos) == 0 {
        motivos.push("nenhum ciclo completo".to_string());
    }
    if taxa > args.max_erros_inesperados {
        motivos.push(format!(
            "erros inesperados {:.4}% > limite {:.4}%",
            taxa * 100.0,
            args.max_erros_inesperados * 100.0
        ));
    }
    if let (Some(c), Some(a), Some(f)) = (crescimento, rss_aquecido, rss_final) {
        // Só reprova se crescer em % E em valor absoluto (> 64 MB).
        if c > args.max_crescimento_memoria_pct && f.saturating_sub(a) > 64 * 1_048_576 {
            motivos.push(format!(
                "memória cresceu {c:.0}% ({} → {} MB)",
                a / 1_048_576,
                f / 1_048_576
            ));
        }
    }
    let (mok, mfalha) = (m.n(&m.mediamtx_ok), m.n(&m.mediamtx_falhas));
    if mtx.is_some() && mok + mfalha > 0 {
        let disp = mok as f64 / (mok + mfalha) as f64;
        if disp < args.min_saude_mediamtx {
            motivos.push(format!(
                "MediaMTX disponível só {:.1}% do tempo",
                disp * 100.0
            ));
        }
    }
    if !saude_final {
        motivos.push("/health não respondeu no fim".into());
    }
    let fim = Utc::now();
    let rel = Relatorio {
        run_id: run_id.clone(),
        aprovado: motivos.is_empty(),
        motivos,
        inicio,
        fim,
        duracao_s: t0.elapsed().as_secs(),
        config: args.clone(),
        ciclos: m.n(&m.ciclos),
        requisicoes,
        ok: m.n(&m.ok),
        erros_plataforma: m.n(&m.erros_plataforma),
        erros_inesperados: inesperados,
        taxa_erros_inesperados: taxa,
        latencia: m.total(),
        rss_inicial: rss_aquecido,
        rss_final,
        rss_pico,
        crescimento_memoria_pct: crescimento,
        mediamtx_ok: mok,
        mediamtx_falhas: mfalha,
        publicacoes_ok: m.n(&m.publicacoes_ok),
        publicacoes_falhas: m.n(&m.publicacoes_falhas),
        conexoes_derrubadas: m.n(&m.kicks),
        renovacoes_token: auth.renovacoes(),
        chamadas_plataformas: sim
            .contadores()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        ultimos_erros: m.ultimos_erros(),
    };

    let json_rel = serde_json::to_string_pretty(&rel)?;
    sqlx::query(
        "UPDATE soak_runs SET finished_at = ?, status = ?, cycles = ?, requests = ?, ok = ?, \
         platform_errors = ?, unexpected_errors = ?, report_json = ? WHERE id = ?",
    )
    .bind(fim)
    .bind(if rel.aprovado { "passed" } else { "failed" })
    .bind(rel.ciclos as i64)
    .bind(rel.requisicoes as i64)
    .bind(rel.ok as i64)
    .bind(rel.erros_plataforma as i64)
    .bind(rel.erros_inesperados as i64)
    .bind(&json_rel)
    .bind(&run_id)
    .execute(&pool)
    .await?;
    let mut final_painel = serde_json::to_value(&rel)?;
    final_painel["status"] = json!(if rel.aprovado { "passed" } else { "failed" });
    *painel.write().await = Some(final_painel);

    std::fs::write(args.saida.join("relatorio.json"), &json_rel)?;
    std::fs::write(args.saida.join("relatorio.md"), relatorio_md(&rel))?;
    tracing::info!(
        "soak {}: {} — relatório em {}",
        if rel.aprovado {
            "APROVADO"
        } else {
            "REPROVADO"
        },
        rel.run_id,
        args.saida.join("relatorio.md").display()
    );

    let _ = tx_parar.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(15), servidor).await;
    pool.close().await;
    Ok(rel)
}

async fn gravar_retrato(pool: &sqlx::SqlitePool, r: &Retrato) {
    let res = sqlx::query(
        "INSERT INTO soak_metrics (run_id, at, elapsed_secs, cycles, requests, ok, platform_errors, \
         unexpected_errors, p50_ms, p95_ms, p99_ms, max_ms, rss_bytes, cpu_percent, mediamtx_ok, \
         mediamtx_paths, token_refreshes) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&r.run_id)
    .bind(crate::util::agora())
    .bind(r.decorrido_s as i64)
    .bind(r.ciclos as i64)
    .bind(r.requisicoes as i64)
    .bind(r.ok as i64)
    .bind(r.erros_plataforma as i64)
    .bind(r.erros_inesperados as i64)
    .bind(r.janela.p50_ms)
    .bind(r.janela.p95_ms)
    .bind(r.janela.p99_ms)
    .bind(r.janela.max_ms)
    .bind(r.rss_bytes.map(|v| v as i64))
    .bind(r.cpu_percent.map(f64::from))
    .bind(r.mediamtx_ok)
    .bind(r.mediamtx_paths.map(|v| v as i64))
    .bind(r.renovacoes_token as i64)
    .execute(pool)
    .await;
    if let Err(e) = res {
        tracing::warn!("soak: não gravei as métricas: {e}");
    }
}

fn mb(v: Option<u64>) -> String {
    v.map_or("—".into(), |b| {
        format!("{:.1} MB", b as f64 / 1_048_576.0)
    })
}

pub fn relatorio_md(r: &Relatorio) -> String {
    let mut s = String::new();
    let veredito = if r.aprovado {
        "✅ APROVADO"
    } else {
        "❌ REPROVADO"
    };
    s.push_str(&format!(
        "# Relatório do soak — Sintonia Social\n\n**{veredito}** · `{}`\n\n",
        r.run_id
    ));
    if !r.motivos.is_empty() {
        s.push_str("## Motivos\n\n");
        for m in &r.motivos {
            s.push_str(&format!("- {m}\n"));
        }
        s.push('\n');
    }
    s.push_str("## Resumo\n\n| Métrica | Valor |\n| --- | --- |\n");
    let linhas = [
        ("Início (UTC)", r.inicio.to_rfc3339()),
        ("Duração", format!("{} s", r.duracao_s)),
        ("Ciclos completos", r.ciclos.to_string()),
        ("Requisições", r.requisicoes.to_string()),
        ("OK", r.ok.to_string()),
        (
            "Falhas de plataforma que chegaram à API (502)",
            r.erros_plataforma.to_string(),
        ),
        (
            "Erros inesperados",
            format!(
                "{} ({:.4}%)",
                r.erros_inesperados,
                r.taxa_erros_inesperados * 100.0
            ),
        ),
        (
            "Latência p50 / p95 / p99",
            format!(
                "{:.1} / {:.1} / {:.1} ms",
                r.latencia.p50_ms, r.latencia.p95_ms, r.latencia.p99_ms
            ),
        ),
        ("Latência máxima", format!("{:.1} ms", r.latencia.max_ms)),
        (
            "Memória (aquecido → fim, pico)",
            format!(
                "{} → {} ({})",
                mb(r.rss_inicial),
                mb(r.rss_final),
                mb(r.rss_pico)
            ),
        ),
        (
            "Crescimento de memória",
            r.crescimento_memoria_pct
                .map_or("—".into(), |c| format!("{c:.1}%")),
        ),
        (
            "MediaMTX (ok / falhas)",
            format!("{} / {}", r.mediamtx_ok, r.mediamtx_falhas),
        ),
        (
            "Publicações ffmpeg (ok / falhas)",
            format!("{} / {}", r.publicacoes_ok, r.publicacoes_falhas),
        ),
        (
            "Conexões RTMP derrubadas",
            r.conexoes_derrubadas.to_string(),
        ),
        ("Renovações de token", r.renovacoes_token.to_string()),
    ];
    for (k, v) in linhas {
        s.push_str(&format!("| {k} | {v} |\n"));
    }
    s.push_str("\n## Chamadas às plataformas simuladas\n\n| Chamada | Total |\n| --- | --- |\n");
    for (k, v) in &r.chamadas_plataformas {
        s.push_str(&format!("| `{k}` | {v} |\n"));
    }
    if !r.ultimos_erros.is_empty() {
        s.push_str("\n## Últimos erros inesperados\n\n");
        for e in &r.ultimos_erros {
            s.push_str(&format!("- `{}`\n", e.replace('`', "'")));
        }
    }
    s
}
