//! Simulador das APIs externas (Google OAuth, YouTube Data API v3 e Meta Graph
//! API) — só o pedaço que o Sintonia Social usa. Serve para:
//!
//! - os testes de integração (`tests/`), sem rede nem contas reais;
//! - o teste soak, com **injeção de falhas e latência** e URLs de ingestão
//!   apontando para o MediaMTX (assim o encoder de teste publica de verdade).
//!
//! Nunca é usado no fluxo de produção.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Form, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

#[derive(Debug, Clone)]
pub struct SimConfig {
    /// 0.0–1.0: chance de cada chamada devolver 503.
    pub taxa_falha: f64,
    /// Latência artificial (mín, máx) em ms.
    pub latencia_ms: (u64, u64),
    /// Base das URLs de ingestão devolvidas (ex.: o MediaMTX do soak).
    pub rtmp_base: String,
    /// Validade do access_token emitido (curta no soak para exercitar a renovação).
    pub token_expira_em_s: i64,
    /// Quantas transições para `live` falham com `errorStreamInactive` antes de aceitar.
    pub transicoes_sem_sinal: u32,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            taxa_falha: 0.0,
            latencia_ms: (0, 0),
            rtmp_base: "rtmp://127.0.0.1:1935".into(),
            token_expira_em_s: 3600,
            transicoes_sem_sinal: 0,
        }
    }
}

#[derive(Debug)]
struct Interno {
    rtmp_base: String,
    token_expira_em_s: i64,
    taxa_falha_ppm: AtomicU64,
    lat_min: AtomicU64,
    lat_max: AtomicU64,
    transicoes_sem_sinal: AtomicU32,
    seq: AtomicU64,
    /// access_token → validade
    tokens: Mutex<HashMap<String, Instant>>,
    contadores: Mutex<HashMap<&'static str, u64>>,
}

#[derive(Debug, Clone)]
pub struct Simulador(Arc<Interno>);

pub const PAGINA_ID: &str = "1234567890";
pub const PAGINA_NOME: &str = "Emissora Sintonia (simulada)";

impl Simulador {
    pub fn new(cfg: SimConfig) -> Self {
        let s = Self(Arc::new(Interno {
            rtmp_base: cfg.rtmp_base.trim_end_matches('/').to_string(),
            token_expira_em_s: cfg.token_expira_em_s,
            taxa_falha_ppm: AtomicU64::new(0),
            lat_min: AtomicU64::new(0),
            lat_max: AtomicU64::new(0),
            transicoes_sem_sinal: AtomicU32::new(cfg.transicoes_sem_sinal),
            seq: AtomicU64::new(1),
            tokens: Mutex::default(),
            contadores: Mutex::default(),
        }));
        s.definir_falhas(cfg.taxa_falha, cfg.latencia_ms);
        s
    }

    /// Muda a injeção de falhas/latência com o simulador rodando.
    pub fn definir_falhas(&self, taxa: f64, latencia_ms: (u64, u64)) {
        let ppm = (taxa.clamp(0.0, 1.0) * 1_000_000.0) as u64;
        self.0.taxa_falha_ppm.store(ppm, Ordering::Relaxed);
        self.0.lat_min.store(latencia_ms.0, Ordering::Relaxed);
        self.0
            .lat_max
            .store(latencia_ms.1.max(latencia_ms.0), Ordering::Relaxed);
    }

    pub fn definir_transicoes_sem_sinal(&self, n: u32) {
        self.0.transicoes_sem_sinal.store(n, Ordering::Relaxed);
    }

    /// Invalida todos os access_tokens (simula expiração/revogação no Google).
    pub fn expirar_tokens(&self) {
        self.0.tokens.lock().expect("trava").clear();
    }

    pub fn contador(&self, nome: &str) -> u64 {
        self.0
            .contadores
            .lock()
            .expect("trava")
            .get(nome)
            .copied()
            .unwrap_or(0)
    }

    pub fn contadores(&self) -> HashMap<&'static str, u64> {
        self.0.contadores.lock().expect("trava").clone()
    }

    fn contar(&self, nome: &'static str) {
        *self
            .0
            .contadores
            .lock()
            .expect("trava")
            .entry(nome)
            .or_default() += 1;
    }

    fn proximo(&self) -> u64 {
        self.0.seq.fetch_add(1, Ordering::Relaxed)
    }

    fn emitir_token(&self) -> String {
        let t = format!("ya29.sim-{}", self.proximo());
        let validade = Instant::now() + Duration::from_secs(self.0.token_expira_em_s.max(1) as u64);
        let mut tokens = self.0.tokens.lock().expect("trava");
        let agora = Instant::now();
        tokens.retain(|_, v| *v > agora);
        tokens.insert(t.clone(), validade);
        t
    }

    fn token_valido(&self, h: &HeaderMap) -> bool {
        let Some(t) = h
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
        else {
            return false;
        };
        self.0
            .tokens
            .lock()
            .expect("trava")
            .get(t)
            .is_some_and(|v| *v > Instant::now())
    }

    pub fn router(&self) -> Router {
        Router::new()
            .route("/google/token", post(google_token))
            .route(
                "/youtube/v3/liveStreams",
                post(yt_stream_criar).get(yt_stream_buscar),
            )
            .route(
                "/youtube/v3/liveBroadcasts",
                post(yt_broadcast_criar).put(yt_broadcast_alterar),
            )
            .route("/youtube/v3/liveBroadcasts/bind", post(yt_bind))
            .route("/youtube/v3/liveBroadcasts/transition", post(yt_transicao))
            .route("/graph/{v}/oauth/access_token", get(fb_token))
            .route("/graph/{v}/me/accounts", get(fb_paginas))
            .route("/graph/{v}/{page}/live_videos", post(fb_live_criar))
            .route("/graph/{v}/{id}", get(fb_live_ver).post(fb_live_alterar))
            .layer(middleware::from_fn_with_state(self.clone(), falhas))
            .with_state(self.clone())
    }

    /// Sobe o simulador numa porta livre de 127.0.0.1.
    pub async fn iniciar(&self) -> std::io::Result<(SocketAddr, JoinHandle<()>)> {
        let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let end = ouvinte.local_addr()?;
        let app = self.router();
        let h = tokio::spawn(async move {
            let _ = axum::serve(ouvinte, app).await;
        });
        Ok((end, h))
    }

    /// Aponta a configuração do Sintonia Social para este simulador.
    pub fn configurar(cfg: &mut crate::config::Config, end: SocketAddr) {
        let base = format!("http://{end}");
        cfg.google_client_id = Some("sim-client".into());
        cfg.google_client_secret = Some("sim-secret".into());
        cfg.google_auth_url = format!("{base}/google/auth");
        cfg.google_token_url = format!("{base}/google/token");
        cfg.youtube_api_base = format!("{base}/youtube/v3");
        cfg.meta_app_id = Some("sim-app".into());
        cfg.meta_app_secret = Some("sim-app-secret".into());
        cfg.facebook_page_id = Some(PAGINA_ID.into());
        cfg.meta_graph_base = format!("{base}/graph");
        cfg.meta_dialog_base = format!("{base}/facebook");
    }
}

fn erro_google(status: StatusCode, motivo: &str, msg: &str) -> Response {
    let corpo =
        json!({"error": {"code": status.as_u16(), "message": msg, "errors": [{"reason": motivo}]}});
    (status, Json(corpo)).into_response()
}

fn erro_meta(status: StatusCode, msg: &str, code: u32) -> Response {
    (
        status,
        Json(json!({"error": {"message": msg, "type": "OAuthException", "code": code}})),
    )
        .into_response()
}

async fn falhas(State(s): State<Simulador>, req: Request, next: Next) -> Response {
    let (min, max) = (
        s.0.lat_min.load(Ordering::Relaxed),
        s.0.lat_max.load(Ordering::Relaxed),
    );
    if max > 0 {
        tokio::time::sleep(Duration::from_millis(fastrand::u64(min..=max))).await;
    }
    let ppm = s.0.taxa_falha_ppm.load(Ordering::Relaxed);
    if ppm > 0 && fastrand::u64(0..1_000_000) < ppm {
        s.contar("falhas_injetadas");
        return erro_google(
            StatusCode::SERVICE_UNAVAILABLE,
            "backendError",
            "falha simulada",
        );
    }
    next.run(req).await
}

// ---------------------------------------------------------------- Google ----

async fn google_token(
    State(s): State<Simulador>,
    Form(f): Form<HashMap<String, String>>,
) -> Response {
    match f.get("grant_type").map(String::as_str) {
        Some("authorization_code") if f.get("code").is_some_and(|c| c.starts_with("sim-")) => {
            s.contar("google_code");
            let n = s.proximo();
            Json(json!({
                "access_token": s.emitir_token(),
                "expires_in": s.0.token_expira_em_s,
                "refresh_token": format!("1//sim-refresh-{n}"),
                "scope": crate::platforms::google::ESCOPO_YOUTUBE,
                "token_type": "Bearer",
            }))
            .into_response()
        }
        Some("refresh_token")
            if f.get("refresh_token")
                .is_some_and(|r| r.starts_with("1//sim-")) =>
        {
            s.contar("google_refresh");
            Json(json!({
                "access_token": s.emitir_token(),
                "expires_in": s.0.token_expira_em_s,
                "token_type": "Bearer",
            }))
            .into_response()
        }
        _ => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant", "error_description": "código/refresh inválido"})),
        )
            .into_response(),
    }
}

// --------------------------------------------------------------- YouTube ----

macro_rules! exigir_token {
    ($s:expr, $h:expr) => {
        if !$s.token_valido(&$h) {
            return erro_google(StatusCode::UNAUTHORIZED, "authError", "Invalid Credentials");
        }
    };
}

fn stream_json(s: &Simulador, id: &str) -> Value {
    json!({
        "id": id,
        "cdn": { "ingestionType": "rtmp", "ingestionInfo": {
            "ingestionAddress": format!("{}/youtube", s.0.rtmp_base),
            "rtmpsIngestionAddress": Value::Null,
            "streamName": format!("yt-{id}"),
        }},
    })
}

async fn yt_stream_criar(
    State(s): State<Simulador>,
    h: HeaderMap,
    Json(c): Json<Value>,
) -> Response {
    exigir_token!(s, h);
    if c["contentDetails"]["isReusable"] != true {
        return erro_google(
            StatusCode::BAD_REQUEST,
            "invalidValue",
            "esperado isReusable=true",
        );
    }
    s.contar("yt_stream_criar");
    let id = format!("stream{}", s.proximo());
    Json(stream_json(&s, &id)).into_response()
}

async fn yt_stream_buscar(
    State(s): State<Simulador>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    exigir_token!(s, h);
    s.contar("yt_stream_buscar");
    let itens: Vec<Value> = q
        .get("id")
        .map(|id| stream_json(&s, id))
        .into_iter()
        .collect();
    Json(json!({ "items": itens })).into_response()
}

async fn yt_broadcast_criar(
    State(s): State<Simulador>,
    h: HeaderMap,
    Json(c): Json<Value>,
) -> Response {
    exigir_token!(s, h);
    let titulo = c["snippet"]["title"].as_str().unwrap_or_default();
    if titulo.is_empty() || c["snippet"]["scheduledStartTime"].as_str().is_none() {
        return erro_google(
            StatusCode::BAD_REQUEST,
            "invalidTitle",
            "título e horário obrigatórios",
        );
    }
    s.contar("yt_broadcast_criar");
    Json(json!({ "id": format!("bc{}", s.proximo()), "status": {"lifeCycleStatus": "created"} }))
        .into_response()
}

async fn yt_broadcast_alterar(
    State(s): State<Simulador>,
    h: HeaderMap,
    Json(c): Json<Value>,
) -> Response {
    exigir_token!(s, h);
    match c["status"]["privacyStatus"].as_str() {
        Some("public") => s.contar("yt_privacidade_public"),
        Some("unlisted") => s.contar("yt_privacidade_unlisted"),
        Some("private") => s.contar("yt_privacidade_private"),
        Some(_) => {
            return erro_google(
                StatusCode::BAD_REQUEST,
                "invalidPrivacyStatus",
                "privacyStatus inválido",
            );
        }
        None => {}
    }
    if c.get("snippet").is_some() {
        s.contar("yt_broadcast_alterar");
    }
    Json(c).into_response()
}

async fn yt_bind(
    State(s): State<Simulador>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    exigir_token!(s, h);
    if !q.contains_key("streamId") {
        return erro_google(
            StatusCode::BAD_REQUEST,
            "streamNotFound",
            "streamId ausente",
        );
    }
    s.contar("yt_bind");
    Json(json!({ "id": q.get("id") })).into_response()
}

async fn yt_transicao(
    State(s): State<Simulador>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    exigir_token!(s, h);
    let estado = q.get("broadcastStatus").cloned().unwrap_or_default();
    if estado == "live" {
        let sem_sinal =
            s.0.transicoes_sem_sinal
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
                .is_ok();
        if sem_sinal {
            s.contar("yt_transicao_sem_sinal");
            return erro_google(
                StatusCode::FORBIDDEN,
                "errorStreamInactive",
                "stream inativo",
            );
        }
        s.contar("yt_transicao_live");
    } else {
        s.contar("yt_transicao_complete");
    }
    Json(json!({ "id": q.get("id"), "status": {"lifeCycleStatus": estado} })).into_response()
}

// ------------------------------------------------------------------ Meta ----

fn tem_bearer(h: &HeaderMap) -> bool {
    h.get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("Bearer EA"))
}

async fn fb_token(
    State(s): State<Simulador>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let ok = q.get("code").is_some_and(|c| c.starts_with("sim-"))
        || q.get("fb_exchange_token")
            .is_some_and(|t| t.starts_with("EA"));
    if !ok {
        return erro_meta(StatusCode::BAD_REQUEST, "código/token inválido", 100);
    }
    s.contar("fb_token");
    Json(json!({ "access_token": format!("EAAUSER{}", s.proximo()), "expires_in": 5_184_000 }))
        .into_response()
}

async fn fb_paginas(State(s): State<Simulador>, h: HeaderMap) -> Response {
    if !tem_bearer(&h) {
        return erro_meta(StatusCode::UNAUTHORIZED, "token ausente", 190);
    }
    s.contar("fb_paginas");
    Json(json!({ "data": [{ "id": PAGINA_ID, "name": PAGINA_NOME, "access_token": "EAAPAGE-sim" }] }))
        .into_response()
}

async fn fb_live_criar(
    State(s): State<Simulador>,
    h: HeaderMap,
    Path((_, pagina)): Path<(String, String)>,
    Form(f): Form<HashMap<String, String>>,
) -> Response {
    if !tem_bearer(&h) {
        return erro_meta(StatusCode::UNAUTHORIZED, "token ausente", 190);
    }
    if pagina != PAGINA_ID || f.get("title").is_none_or(|t| t.is_empty()) {
        return erro_meta(StatusCode::BAD_REQUEST, "página ou título inválido", 100);
    }
    s.contar("fb_live_criar");
    // Como a Graph API às vezes faz: só o id; a URL vem no GET seguinte.
    Json(json!({ "id": format!("{}", 9_000_000 + s.proximo()) })).into_response()
}

async fn fb_live_ver(
    State(s): State<Simulador>,
    h: HeaderMap,
    Path((_, id)): Path<(String, String)>,
) -> Response {
    if !tem_bearer(&h) {
        return erro_meta(StatusCode::UNAUTHORIZED, "token ausente", 190);
    }
    s.contar("fb_live_ver");
    Json(json!({
        "id": id,
        "status": "UNPUBLISHED",
        "secure_stream_url": format!("{}/rtmp/FB-{id}-0-sim?s_bl=1&s_sw=0", s.0.rtmp_base),
    }))
    .into_response()
}

async fn fb_live_alterar(
    State(s): State<Simulador>,
    h: HeaderMap,
    Path((_, _id)): Path<(String, String)>,
    Form(f): Form<HashMap<String, String>>,
) -> Response {
    if !tem_bearer(&h) {
        return erro_meta(StatusCode::UNAUTHORIZED, "token ausente", 190);
    }
    match (
        f.get("status").map(String::as_str),
        f.get("end_live_video").map(String::as_str),
    ) {
        (Some("LIVE_NOW"), _) => s.contar("fb_live_now"),
        (_, Some("true")) => s.contar("fb_encerrar"),
        _ => s.contar("fb_live_alterar"),
    }
    Json(json!({ "success": true })).into_response()
}
