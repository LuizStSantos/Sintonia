//! Contas: login salvo (YouTube/Facebook), conta do Instagram e stream fixo.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::agents::auth_token::StatusConta;
use crate::error::{AppError, AppResult};
use crate::models::{InstagramAccount, Platform, YoutubeStreamRow};
use crate::platforms::instagram::{MSG_PRE_REQUISITO, TIPOS_CONTA};
use crate::repo;
use crate::state::AppState;

fn plataforma_api(p: &str) -> AppResult<Platform> {
    match Platform::parse(p) {
        Some(p @ (Platform::Youtube | Platform::Facebook)) => Ok(p),
        _ => Err(AppError::Validacao(format!(
            "plataforma sem login por API: {p}"
        ))),
    }
}

pub async fn status(State(s): State<AppState>) -> AppResult<Json<Value>> {
    let contas: Vec<StatusConta> = s.auth.status().await?;
    let ig = repo::instagram(&s.db).await?;
    Ok(Json(json!({
        "contas": contas,
        "instagram": ig,
        "instagram_pre_requisito": MSG_PRE_REQUISITO,
    })))
}

pub async fn url_oauth(State(s): State<AppState>, Path(p): Path<String>) -> AppResult<Json<Value>> {
    let p = plataforma_api(&p)?;
    Ok(Json(json!({ "url": s.auth.iniciar_oauth(p).await? })))
}

pub async fn desconectar(
    State(s): State<AppState>,
    Path(p): Path<String>,
) -> AppResult<StatusCode> {
    s.auth.desconectar(plataforma_api(&p)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn renovar_youtube(State(s): State<AppState>) -> AppResult<Json<Value>> {
    s.auth.renovar_youtube(true).await?;
    let t = repo::token(&s.db, Platform::Youtube).await?;
    Ok(Json(
        json!({ "renovado": true, "expires_at": t.and_then(|t| t.expires_at) }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct TokenManual {
    pub user_access_token: String,
}

pub async fn facebook_com_token(
    State(s): State<AppState>,
    Json(t): Json<TokenManual>,
) -> AppResult<StatusCode> {
    s.auth
        .conectar_facebook_com_token(t.user_access_token.trim())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
pub struct RetornoOAuth {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

/// Página simples que volta ao painel (o callback é aberto no navegador).
fn pagina_retorno(ok: bool, msg: &str) -> Response {
    let cor = if ok { "var(--green)" } else { "var(--red)" };
    let msg = msg.replace('<', "&lt;").replace('>', "&gt;");
    let html = format!(
        "<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\">\
         <link rel=\"stylesheet\" href=\"/app.css\"><title>Sintonia Social</title></head>\
         <body class=\"retorno\"><div class=\"card\"><p style=\"color:{cor}\">{msg}</p>\
         <a class=\"btn-primary\" href=\"/\">Voltar ao painel</a></div></body></html>"
    );
    let status = if ok {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    (status, Html(html)).into_response()
}

async fn concluir(s: &AppState, p: Platform, r: RetornoOAuth) -> Response {
    if let Some(e) = r.error {
        return pagina_retorno(
            false,
            &format!("{p}: {e} {}", r.error_description.unwrap_or_default()),
        );
    }
    let (Some(code), Some(state)) = (r.code, r.state) else {
        return pagina_retorno(false, "retorno do OAuth sem code/state");
    };
    let res = match p {
        Platform::Facebook => s.auth.concluir_facebook(&code, &state).await,
        _ => s.auth.concluir_youtube(&code, &state).await,
    };
    match res {
        Ok(()) => pagina_retorno(true, &format!("{p} conectado. O login fica salvo.")),
        Err(e) => pagina_retorno(false, &e.to_string()),
    }
}

pub async fn callback_youtube(
    State(s): State<AppState>,
    Query(r): Query<RetornoOAuth>,
) -> Response {
    concluir(&s, Platform::Youtube, r).await
}

pub async fn callback_facebook(
    State(s): State<AppState>,
    Query(r): Query<RetornoOAuth>,
) -> Response {
    concluir(&s, Platform::Facebook, r).await
}

#[derive(Debug, Deserialize)]
pub struct ContaInstagram {
    pub username: String,
    pub account_type: String,
    /// O usuário confirma que a conta é profissional e tem Live liberada.
    pub live_enabled: bool,
}

pub async fn instagram_ver(State(s): State<AppState>) -> AppResult<Json<Value>> {
    Ok(Json(json!({
        "conta": repo::instagram(&s.db).await?,
        "pre_requisito": MSG_PRE_REQUISITO,
        "tipos": TIPOS_CONTA,
    })))
}

pub async fn instagram_salvar(
    State(s): State<AppState>,
    Json(c): Json<ContaInstagram>,
) -> AppResult<Json<Option<InstagramAccount>>> {
    let usuario = c.username.trim().trim_start_matches('@');
    if usuario.is_empty() || usuario.len() > 30 {
        return Err(AppError::Validacao(
            "informe o @ da conta do Instagram".into(),
        ));
    }
    if !TIPOS_CONTA.contains(&c.account_type.as_str()) {
        return Err(AppError::Validacao(format!(
            "o Instagram só libera Live por software em conta profissional: use creator \
             (Criador de Conteúdo) ou business (Comercial). {MSG_PRE_REQUISITO}"
        )));
    }
    repo::salvar_instagram(&s.db, usuario, &c.account_type, c.live_enabled).await?;
    Ok(Json(repo::instagram(&s.db).await?))
}

pub async fn stream_ver(State(s): State<AppState>) -> AppResult<Json<Option<YoutubeStreamRow>>> {
    Ok(Json(repo::youtube_stream(&s.db).await?.map(|mut st| {
        st.stream_name = crate::util::mascarar(&st.stream_name);
        st
    })))
}

/// Cria (se faltar) e confere o stream fixo do YouTube.
pub async fn stream_garantir(State(s): State<AppState>) -> AppResult<Json<YoutubeStreamRow>> {
    let mut st = s.metadados.verificar_stream_youtube().await?;
    st.stream_name = crate::util::mascarar(&st.stream_name);
    Ok(Json(st))
}
