//! App desktop (janela nativa) do Sintonia Social — Windows, macOS e Linux.
//!
//! O mesmo executável sobe a API (para o software estilo vMix consultar
//! `GET /api/encoder/active-targets`) e os agentes em segundo plano, e mostra
//! a janela de operação. Fechou a janela, a API para junto.

mod app;
pub mod config_local;
pub mod navegador;
pub mod tema;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Context;
use tokio::sync::watch;

use crate::state::AppState;
use config_local::Pastas;

pub use app::{EstadoServidor, Ponte};

const ICONE_PNG: &[u8] = include_bytes!("../../assets/icones/icone-256.png");

/// Ponto de entrada do executável `sintonia-social`.
pub fn executar() -> anyhow::Result<()> {
    let pastas = Pastas::do_sistema()?;
    // Configuração antes do runtime (o carregamento mexe no ambiente do processo).
    let cfg = config_local::preparar(&pastas);
    let _log = iniciar_log(&pastas);
    let cfg = match cfg {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(erro = %format!("{e:#}"), "configuração inválida");
            return app::mostrar_erro_fatal(
                opcoes_janela(),
                format!(
                    "{e:#}\n\nCorrija o arquivo de configuração e abra o app de novo:\n{}",
                    pastas.arquivo_env().display()
                ),
            );
        }
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("sintonia-social")
        .build()
        .context("não consegui iniciar o runtime")?;

    let banco_proprio = std::env::var("DATABASE_URL")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let pool = rt.block_on(async {
        match &banco_proprio {
            Some(url) => crate::db::conectar(url).await,
            None => crate::db::conectar_arquivo(&pastas.banco()).await,
        }
    });
    let pool = match pool {
        Ok(p) => p,
        Err(e) => {
            return app::mostrar_erro_fatal(
                opcoes_janela(),
                format!("Não consegui abrir o banco de dados: {e:#}"),
            );
        }
    };
    let mut cfg = cfg;
    if banco_proprio.is_none() {
        cfg.database_url = pastas.banco().display().to_string();
    }
    let state = AppState::new(pool, cfg);

    // API + agentes no mesmo processo.
    let (parar_tx, parar_rx) = watch::channel(false);
    let servidor = Arc::new(Mutex::new(EstadoServidor::Iniciando));
    let tarefa_servidor = {
        let state = state.clone();
        let servidor = servidor.clone();
        rt.spawn(async move {
            let addr = state.cfg.bind_addr;
            match tokio::net::TcpListener::bind(addr).await {
                Ok(ouvinte) => {
                    tracing::info!(%addr, "API no ar");
                    *servidor.lock().unwrap_or_else(|e| e.into_inner()) =
                        EstadoServidor::NoAr(addr);
                    if let Err(e) = crate::servir(state, ouvinte, parar_rx).await {
                        tracing::error!(erro = %e, "API parou com erro");
                        *servidor.lock().unwrap_or_else(|e| e.into_inner()) =
                            EstadoServidor::Falhou(e.to_string());
                    }
                }
                Err(e) => {
                    tracing::error!(%addr, erro = %e, "não consegui abrir a porta da API");
                    *servidor.lock().unwrap_or_else(|e| e.into_inner()) =
                        EstadoServidor::Falhou(format!(
                            "a porta {addr} não abriu ({e}). Outro Sintonia Social aberto? \
                             Troque BIND_ADDR em Configurações."
                        ));
                }
            }
        })
    };

    let ponte_rt = rt.handle().clone();
    let res = eframe::run_native(
        "Sintonia Social",
        opcoes_janela(),
        Box::new(move |cc| {
            Ok(Box::new(app::SocialApp::new(
                cc,
                Ponte::new(ponte_rt, cc.egui_ctx.clone(), state),
                servidor,
                pastas,
            )))
        }),
    );

    let _ = parar_tx.send(true);
    rt.block_on(async {
        let _ = tokio::time::timeout(Duration::from_secs(5), tarefa_servidor).await;
    });
    rt.shutdown_timeout(Duration::from_secs(2));
    res.map_err(|e| anyhow::anyhow!("falha na janela: {e}"))
}

fn opcoes_janela() -> eframe::NativeOptions {
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Sintonia Social")
        .with_app_id("sintonia-social")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([860.0, 540.0]);
    if let Ok(icone) = eframe::icon_data::from_png_bytes(ICONE_PNG) {
        vp = vp.with_icon(Arc::new(icone));
    }
    eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    }
}

/// Log em arquivo na pasta de dados (no Windows não há console).
fn iniciar_log(pastas: &Pastas) -> Option<()> {
    use tracing_subscriber::EnvFilter;
    let arquivo = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(pastas.log())
        .ok()?;
    let filtro = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,hyper=warn,eframe=warn,egui=warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filtro)
        .with_ansi(false)
        .with_writer(Mutex::new(arquivo))
        .try_init()
        .ok()
}
