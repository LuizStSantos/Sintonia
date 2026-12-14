//! Estado compartilhado pela API e pelos agentes.

use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;
use sqlx::SqlitePool;
use tokio::sync::{RwLock, watch};
use tokio::task::JoinHandle;

use crate::agents::{AuthTokenAgent, SchedulerGoLiveAgent, StreamMetadataAgent};
use crate::config::Config;
use crate::platforms::cliente_http;

/// Último retrato do soak em andamento (lido por `GET /api/soak/status`).
pub type PainelSoak = Arc<RwLock<Option<Value>>>;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub cfg: Arc<Config>,
    pub auth: AuthTokenAgent,
    pub metadados: StreamMetadataAgent,
    pub agendador: SchedulerGoLiveAgent,
    pub soak: PainelSoak,
    pub iniciado_em: Instant,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState").finish_non_exhaustive()
    }
}

impl AppState {
    pub fn new(db: SqlitePool, cfg: Config) -> Self {
        let cfg = Arc::new(cfg);
        let http = cliente_http();
        let auth = AuthTokenAgent::new(db.clone(), cfg.clone(), http.clone());
        let metadados = StreamMetadataAgent::new(db.clone(), cfg.clone(), auth.clone(), http);
        let agendador =
            SchedulerGoLiveAgent::new(db.clone(), cfg.clone(), auth.clone(), metadados.clone());
        Self {
            db,
            cfg,
            auth,
            metadados,
            agendador,
            soak: PainelSoak::default(),
            iniciado_em: Instant::now(),
        }
    }

    /// Liga os laços dos agentes em segundo plano.
    pub fn iniciar_agentes(&self, parar: watch::Receiver<bool>) -> Vec<JoinHandle<()>> {
        vec![
            self.auth.clone().iniciar(parar.clone()),
            self.agendador.clone().iniciar(parar),
        ]
    }
}
