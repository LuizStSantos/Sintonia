//! Executável do Sintonia Social (Windows, macOS e Linux).

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use sintonia_social::{AppState, Config, db, servir};

#[derive(Debug, Parser)]
#[command(
    name = "sintonia-social-servidor",
    version,
    about = "Sintonia Social — controle de transmissões ao vivo"
)]
struct Cli {
    #[command(subcommand)]
    comando: Option<Comando>,
}

#[derive(Debug, Subcommand)]
enum Comando {
    /// Sobe a API, o painel e os agentes (padrão).
    Servir,
    /// Gera valores aleatórios para ADMIN_TOKEN e ENCODER_API_KEY.
    GerarChaves,
    /// Sobe as plataformas SIMULADAS (Google/YouTube/Meta) para testar o painel
    /// sem contas reais. Mostra as variáveis para apontar o servidor para ele.
    Simulador {
        #[arg(long, default_value_t = 8790)]
        porta: u16,
        /// Base RTMP devolvida como URL de ingestão (ex.: um MediaMTX local).
        #[arg(long, default_value = "rtmp://127.0.0.1:1935")]
        rtmp: String,
    },
    /// Teste soak de longa duração (MediaMTX como alvo de ingestão).
    #[cfg(feature = "soak")]
    Soak(sintonia_social::soak::SoakArgs),
}

fn chave() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,tower_http=info")),
        )
        .init();

    match Cli::parse().comando.unwrap_or(Comando::Servir) {
        Comando::GerarChaves => {
            println!("ADMIN_TOKEN={}", chave());
            println!("ENCODER_API_KEY={}", chave());
            Ok(())
        }
        Comando::Simulador { porta, rtmp } => {
            use sintonia_social::simulador::{SimConfig, Simulador};
            let sim = Simulador::new(SimConfig {
                rtmp_base: rtmp,
                ..Default::default()
            });
            let ouvinte = tokio::net::TcpListener::bind(("127.0.0.1", porta)).await?;
            let mut cfg = Config::base("x".repeat(16), "y".repeat(16));
            Simulador::configurar(&mut cfg, ouvinte.local_addr()?);
            println!(
                "Plataformas simuladas em http://127.0.0.1:{porta} — use no .env do servidor:"
            );
            println!("GOOGLE_CLIENT_ID=sim-client\nGOOGLE_CLIENT_SECRET=sim-secret");
            println!(
                "GOOGLE_AUTH_URL={}\nGOOGLE_TOKEN_URL={}",
                cfg.google_auth_url, cfg.google_token_url
            );
            println!("YOUTUBE_API_BASE={}", cfg.youtube_api_base);
            println!(
                "META_APP_ID=sim-app\nMETA_APP_SECRET=sim-app-secret\nFACEBOOK_PAGE_ID={}",
                sintonia_social::simulador::PAGINA_ID
            );
            println!(
                "META_GRAPH_BASE={}\nMETA_DIALOG_BASE={}",
                cfg.meta_graph_base, cfg.meta_dialog_base
            );
            println!(
                "(o login abre uma URL simulada: troque-a por /oauth/<plataforma>/callback?code=sim-1&state=<state>)"
            );
            axum::serve(ouvinte, sim.router()).await?;
            Ok(())
        }
        #[cfg(feature = "soak")]
        Comando::Soak(args) => {
            let rel = sintonia_social::soak::executar(args).await?;
            if !rel.aprovado {
                anyhow::bail!("soak REPROVADO: {}", rel.motivos.join("; "));
            }
            Ok(())
        }
        Comando::Servir => {
            let cfg = Config::from_env()?;
            let pool = db::conectar(&cfg.database_url).await?;
            let ouvinte = tokio::net::TcpListener::bind(cfg.bind_addr).await?;
            tracing::info!(endereco = %cfg.bind_addr, "Sintonia Social no ar — painel em http://{}/", cfg.bind_addr);
            let (tx, rx) = tokio::sync::watch::channel(false);
            tokio::spawn(async move {
                desligar().await;
                tracing::info!("encerrando...");
                let _ = tx.send(true);
            });
            servir(AppState::new(pool, cfg), ouvinte, rx).await
        }
    }
}

/// Ctrl+C em todos os sistemas; SIGTERM também no Linux/macOS (Docker, systemd).
async fn desligar() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}
