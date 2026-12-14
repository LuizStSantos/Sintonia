//! # Sintonia Social
//!
//! Multi-Stream Control Plane + Encoder Target API do ecossistema Sintonia:
//! título e descrição digitados no painel, login salvo do YouTube e do
//! Facebook, destino opcional do Instagram (conta profissional com Live
//! liberada), liberação por horário ou por API, e a rota que o software
//! estilo vMix consulta para pegar URL + Stream Key.

pub mod agents;
pub mod api;
pub mod config;
pub mod db;
#[cfg(feature = "desktop")]
pub mod desktop;
pub mod error;
pub mod models;
pub mod platforms;
pub mod repo;
pub mod simulador;
#[cfg(feature = "soak")]
pub mod soak;
pub mod state;
pub mod util;

pub use config::Config;
pub use state::AppState;

/// Sobe a API num ouvinte já aberto, com os agentes em segundo plano, até
/// `parar` virar `true`.
pub async fn servir(
    state: AppState,
    ouvinte: tokio::net::TcpListener,
    mut parar: tokio::sync::watch::Receiver<bool>,
) -> anyhow::Result<()> {
    let agentes = state.iniciar_agentes(parar.clone());
    let app = api::router(state);
    axum::serve(ouvinte, app)
        .with_graceful_shutdown(async move {
            while !*parar.borrow() {
                if parar.changed().await.is_err() {
                    break;
                }
            }
        })
        .await?;
    for a in agentes {
        let _ = a.await;
    }
    Ok(())
}
