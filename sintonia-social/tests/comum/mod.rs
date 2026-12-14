//! Base dos testes de integração: banco em memória + simulador das plataformas
//! numa porta local + o roteador real do Sintonia Social.
#![allow(dead_code)]

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use sintonia_social::simulador::{SimConfig, Simulador};
use sintonia_social::{AppState, Config, api, db};

pub const ADMIN: &str = "admin-token-de-teste-123";
pub const ENCODER: &str = "encoder-key-de-teste-456";

pub struct Ctx {
    pub app: Router,
    pub state: AppState,
    pub sim: Simulador,
}

impl Ctx {
    pub async fn novo() -> Self {
        Self::com(SimConfig::default(), |_| {}).await
    }

    pub async fn com(sim_cfg: SimConfig, ajustar: impl FnOnce(&mut Config)) -> Self {
        let sim = Simulador::new(sim_cfg);
        let (end, _h) = sim.iniciar().await.expect("simulador");
        let mut cfg = Config::base(ADMIN, ENCODER);
        Simulador::configurar(&mut cfg, end);
        cfg.database_url = "sqlite::memory:".into();
        ajustar(&mut cfg);
        let pool = db::conectar(&cfg.database_url).await.expect("banco");
        let state = AppState::new(pool, cfg);
        Self {
            app: api::router(state.clone()),
            state,
            sim,
        }
    }

    /// Já com YouTube e Facebook conectados pelos callbacks do OAuth.
    pub async fn conectado() -> Self {
        let c = Self::novo().await;
        c.conectar().await;
        c
    }

    pub async fn req(
        &self,
        metodo: Method,
        uri: &str,
        corpo: Option<Value>,
        cabecalho: Option<(&str, &str)>,
    ) -> (StatusCode, Value) {
        let mut b = Request::builder().method(metodo).uri(uri);
        if let Some((k, v)) = cabecalho {
            b = b.header(k, v);
        }
        let body = match corpo {
            Some(c) => {
                b = b.header("content-type", "application/json");
                Body::from(c.to_string())
            }
            None => Body::empty(),
        };
        let r = self
            .app
            .clone()
            .oneshot(b.body(body).unwrap())
            .await
            .unwrap();
        let status = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        let v = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()));
        (status, v)
    }

    pub async fn admin(
        &self,
        metodo: Method,
        uri: &str,
        corpo: Option<Value>,
    ) -> (StatusCode, Value) {
        let auth = format!("Bearer {ADMIN}");
        self.req(metodo, uri, corpo, Some(("authorization", &auth)))
            .await
    }

    pub async fn encoder(&self) -> (StatusCode, Value) {
        self.req(
            Method::GET,
            "/api/encoder/active-targets",
            None,
            Some(("x-api-key", ENCODER)),
        )
        .await
    }

    pub async fn conectar(&self) {
        for p in ["youtube", "facebook"] {
            let (s, v) = self
                .admin(Method::POST, &format!("/api/auth/{p}/url"), None)
                .await;
            assert_eq!(s, StatusCode::OK, "{v}");
            let url = url::Url::parse(v["url"].as_str().unwrap()).unwrap();
            let state = url
                .query_pairs()
                .find(|(k, _)| k == "state")
                .unwrap()
                .1
                .to_string();
            let (s, v) = self
                .req(
                    Method::GET,
                    &format!("/oauth/{p}/callback?code=sim-1&state={state}"),
                    None,
                    None,
                )
                .await;
            assert_eq!(s, StatusCode::OK, "callback {p}: {v}");
        }
    }

    pub async fn conta_instagram(&self, tipo: &str, live: bool) -> (StatusCode, Value) {
        self.admin(
            Method::PUT,
            "/api/instagram/conta",
            Some(serde_json::json!({"username": "@emissora", "account_type": tipo, "live_enabled": live})),
        )
        .await
    }
}

pub fn alvo<'a>(live: &'a Value, plataforma: &str) -> &'a Value {
    live["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["platform"] == plataforma)
        .unwrap_or_else(|| panic!("sem destino {plataforma} em {live}"))
}
