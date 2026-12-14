//! Testes de integração (TestRunnerAgent): API REST + agentes, com as
//! plataformas externas trocadas pelo simulador.

mod comum;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use serde_json::json;

use comum::{ADMIN, Ctx, alvo};
use sintonia_social::models::Platform;
use sintonia_social::repo;
use sintonia_social::simulador::SimConfig;

fn nova(titulo: &str) -> serde_json::Value {
    json!({ "title": titulo, "description": "Descrição de teste" })
}

// ------------------------------------------------------------- acesso ----

#[tokio::test]
async fn health_e_publico() {
    let c = Ctx::novo().await;
    let (s, v) = c.req(Method::GET, "/health", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "ok");
    assert_eq!(v["banco"], true);
}

#[tokio::test]
async fn painel_e_servido() {
    let c = Ctx::novo().await;
    let (s, v) = c.req(Method::GET, "/", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(v.as_str().unwrap().contains("Sintonia Social"));
}

#[tokio::test]
async fn api_exige_token_do_painel() {
    let c = Ctx::novo().await;
    let (s, v) = c.req(Method::GET, "/api/lives", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(v["erro"], "nao_autorizado");
    let (s, _) = c
        .req(
            Method::GET,
            "/api/lives",
            None,
            Some(("authorization", "Bearer errado")),
        )
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    // A chave do encoder não abre a API do painel.
    let (s, _) = c
        .req(
            Method::GET,
            "/api/lives",
            None,
            Some(("x-api-key", comum::ENCODER)),
        )
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn encoder_exige_x_api_key() {
    let c = Ctx::novo().await;
    let (s, _) = c
        .req(Method::GET, "/api/encoder/active-targets", None, None)
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let auth = format!("Bearer {ADMIN}");
    let (s, _) = c
        .req(
            Method::GET,
            "/api/encoder/active-targets",
            None,
            Some(("authorization", &auth)),
        )
        .await;
    assert_eq!(
        s,
        StatusCode::UNAUTHORIZED,
        "token do painel não serve para o encoder"
    );
    let (s, v) = c.encoder().await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["lives"], json!([]));
}

// --------------------------------------------------------------- login ----

#[tokio::test]
async fn oauth_salva_login_do_youtube_e_do_facebook() {
    let c = Ctx::conectado().await;
    let yt = repo::token(&c.state.db, Platform::Youtube)
        .await
        .unwrap()
        .unwrap();
    assert!(yt.access_token.starts_with("ya29.sim-"));
    assert!(
        yt.refresh_token
            .as_deref()
            .unwrap()
            .starts_with("1//sim-refresh")
    );
    assert!(yt.expires_at.unwrap() > Utc::now());
    let fb = repo::token(&c.state.db, Platform::Facebook)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fb.access_token, "EAAPAGE-sim");
    assert_eq!(
        fb.account_id.as_deref(),
        Some(sintonia_social::simulador::PAGINA_ID)
    );
    assert!(
        fb.expires_at.is_none(),
        "Page Access Token de longa duração não expira"
    );
    assert!(fb.user_token_expires_at.is_some());

    let (s, v) = c.admin(Method::GET, "/api/auth/status", None).await;
    assert_eq!(s, StatusCode::OK);
    let contas = v["contas"].as_array().unwrap();
    assert!(
        contas
            .iter()
            .all(|c| c["conectado"] == true && c["precisa_reconectar"] == false)
    );
}

#[tokio::test]
async fn callback_com_state_invalido_e_recusado() {
    let c = Ctx::novo().await;
    let (s, _) = c
        .req(
            Method::GET,
            "/oauth/youtube/callback?code=sim-1&state=inventado",
            None,
            None,
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(
        repo::token(&c.state.db, Platform::Youtube)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn state_do_oauth_e_de_uso_unico() {
    let c = Ctx::novo().await;
    let (_, v) = c.admin(Method::POST, "/api/auth/youtube/url", None).await;
    let url = url::Url::parse(v["url"].as_str().unwrap()).unwrap();
    assert!(
        url.query_pairs()
            .any(|(k, v)| k == "access_type" && v == "offline")
    );
    let state = url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .to_string();
    let uri = format!("/oauth/youtube/callback?code=sim-1&state={state}");
    assert_eq!(c.req(Method::GET, &uri, None, None).await.0, StatusCode::OK);
    assert_eq!(
        c.req(Method::GET, &uri, None, None).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn agente_renova_token_perto_de_vencer() {
    let c = Ctx::conectado().await;
    let antes = repo::token(&c.state.db, Platform::Youtube)
        .await
        .unwrap()
        .unwrap();
    // Faltando 1 minuto (margem padrão: 10 min) → a rodada do agente renova.
    sqlx::query("UPDATE oauth_tokens SET expires_at = ? WHERE platform = 'youtube'")
        .bind(Utc::now() + Duration::minutes(1))
        .execute(&c.state.db)
        .await
        .unwrap();
    c.state.auth.rodada().await.unwrap();
    let depois = repo::token(&c.state.db, Platform::Youtube)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(antes.access_token, depois.access_token);
    assert_eq!(
        antes.refresh_token, depois.refresh_token,
        "refresh_token é mantido"
    );
    assert!(depois.expires_at.unwrap() > Utc::now() + Duration::minutes(30));
    assert_eq!(c.sim.contador("google_refresh"), 1);
    assert_eq!(c.state.auth.renovacoes(), 1);

    // Longe de vencer: nada acontece.
    c.state.auth.rodada().await.unwrap();
    assert_eq!(c.sim.contador("google_refresh"), 1);
}

#[tokio::test]
async fn token_vencido_e_renovado_na_hora_de_usar() {
    let c = Ctx::conectado().await;
    sqlx::query("UPDATE oauth_tokens SET expires_at = ? WHERE platform = 'youtube'")
        .bind(Utc::now() - Duration::minutes(5))
        .execute(&c.state.db)
        .await
        .unwrap();
    let (s, v) = c
        .admin(Method::POST, "/api/lives", Some(nova("Com token vencido")))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(alvo(&v, "youtube")["status"], "ready", "{v}");
    assert_eq!(c.sim.contador("google_refresh"), 1);
}

#[tokio::test]
async fn renovacao_recusada_pede_reconexao() {
    let c = Ctx::conectado().await;
    sqlx::query("UPDATE oauth_tokens SET refresh_token = 'revogado' WHERE platform = 'youtube'")
        .execute(&c.state.db)
        .await
        .unwrap();
    let (s, v) = c
        .admin(Method::POST, "/api/auth/youtube/refresh", None)
        .await;
    assert_eq!(s, StatusCode::BAD_GATEWAY, "{v}");
    let (_, v) = c.admin(Method::GET, "/api/auth/status", None).await;
    let yt = v["contas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["platform"] == "youtube")
        .unwrap();
    assert_eq!(yt["precisa_reconectar"], true);
}

// --------------------------------------------------------------- lives ----

#[tokio::test]
async fn cria_live_com_youtube_e_facebook() {
    let c = Ctx::conectado().await;
    let (s, v) = c
        .admin(Method::POST, "/api/lives", Some(nova("Jornal do Meio-Dia")))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["status"], "ready");
    let yt = alvo(&v, "youtube");
    assert_eq!(yt["status"], "ready");
    assert!(yt["rtmp_url"].as_str().unwrap().ends_with("/youtube"));
    assert!(
        yt["stream_key"].as_str().unwrap().starts_with("••••"),
        "chave mascarada no painel"
    );
    let fb = alvo(&v, "facebook");
    assert_eq!(fb["status"], "ready");
    assert!(fb["rtmp_url"].as_str().unwrap().ends_with("/rtmp/"));
    assert!(fb["external_id"].is_string());
    assert_eq!(c.sim.contador("yt_bind"), 1);
    assert_eq!(c.sim.contador("fb_live_criar"), 1);
    assert_eq!(
        c.sim.contador("fb_live_ver"),
        1,
        "URL buscada quando a criação não devolve"
    );
}

#[tokio::test]
async fn stream_fixo_do_youtube_e_reutilizado() {
    let c = Ctx::conectado().await;
    for t in ["Live 1", "Live 2", "Live 3"] {
        let (s, _) = c.admin(Method::POST, "/api/lives", Some(nova(t))).await;
        assert_eq!(s, StatusCode::CREATED);
    }
    assert_eq!(c.sim.contador("yt_stream_criar"), 1, "um liveStream só");
    assert_eq!(
        c.sim.contador("yt_broadcast_criar"),
        3,
        "um liveBroadcast por live"
    );
    assert_eq!(c.sim.contador("yt_bind"), 3);
    let (_, enc) = c.encoder().await;
    let chaves: Vec<_> = enc["lives"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| alvo(l, "youtube")["stream_key"].clone())
        .collect();
    assert_eq!(chaves.len(), 3);
    assert!(
        chaves.windows(2).all(|w| w[0] == w[1]),
        "mesma Stream Key fixa"
    );
}

#[tokio::test]
async fn validacao_de_titulo_e_auto_publish() {
    let c = Ctx::conectado().await;
    let casos = [
        json!({"title": ""}),
        json!({"title": "x".repeat(101)}),
        json!({"title": "Com <tag>"}),
        json!({"title": "Sem horário", "auto_publish": true}),
        json!({"title": "Privacidade", "privacy": "amigos"}),
        json!({"title": "Sem destino", "platforms": []}),
    ];
    for corpo in casos {
        let (s, v) = c
            .admin(Method::POST, "/api/lives", Some(corpo.clone()))
            .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{corpo} → {v}");
        assert_eq!(v["erro"], "validacao");
    }
}

#[tokio::test]
async fn plataforma_nao_conectada_vira_erro_no_destino() {
    let c = Ctx::novo().await; // sem login
    let (s, v) = c
        .admin(Method::POST, "/api/lives", Some(nova("Sem login")))
        .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(v["status"], "error");
    assert!(
        alvo(&v, "youtube")["last_error"]
            .as_str()
            .unwrap()
            .contains("não está conectado")
    );
}

#[tokio::test]
async fn atualiza_titulo_e_propaga() {
    let c = Ctx::conectado().await;
    let (_, v) = c
        .admin(Method::POST, "/api/lives", Some(nova("Antes")))
        .await;
    let id = v["id"].as_str().unwrap();
    let (s, v) = c
        .admin(
            Method::PATCH,
            &format!("/api/lives/{id}"),
            Some(json!({"title": "Depois", "description": "Nova"})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["title"], "Depois");
    assert_eq!(c.sim.contador("yt_broadcast_alterar"), 1);
    assert_eq!(c.sim.contador("fb_live_alterar"), 1);
}

#[tokio::test]
async fn visibilidade_do_youtube_e_reaplicada_ao_entrar_no_ar() {
    let c = Ctx::conectado().await;
    // Padrão: pública.
    let (_, v) = c
        .admin(Method::POST, "/api/lives", Some(nova("Jornal")))
        .await;
    assert_eq!(v["privacy"], "public");
    let id = v["id"].as_str().unwrap().to_string();

    // Trocar para "não listada" chega ao YouTube.
    let (s, v) = c
        .admin(
            Method::PATCH,
            &format!("/api/lives/{id}"),
            Some(json!({"privacy": "unlisted"})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["privacy"], "unlisted");
    assert_eq!(c.sim.contador("yt_privacidade_unlisted"), 1);

    // Valor inválido: 422 e nada muda.
    let (s, _) = c
        .admin(
            Method::PATCH,
            &format!("/api/lives/{id}"),
            Some(json!({"privacy": "aberta"})),
        )
        .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // De volta para pública; ao entrar no ar o app reaplica a visibilidade
    // antes da transição (a live pode ter ficado privada no YouTube Studio).
    c.admin(
        Method::PATCH,
        &format!("/api/lives/{id}"),
        Some(json!({"privacy": "public"})),
    )
    .await;
    let antes = c.sim.contador("yt_privacidade_public");
    let (s, v) = c
        .admin(Method::POST, &format!("/api/lives/{id}/go-live"), None)
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(alvo(&v, "youtube")["status"], "live");
    assert_eq!(c.sim.contador("yt_privacidade_public"), antes + 1);
}

// ----------------------------------------------------------- instagram ----

#[tokio::test]
async fn instagram_exige_conta_profissional_com_live() {
    let c = Ctx::conectado().await;
    let corpo = json!({
        "title": "Com Instagram",
        "platforms": ["youtube"],
        "instagram": {
            "rtmp_url": "rtmps://edgetee-upload-gru1.xx.fbcdn.net:443/rtmp/",
            "stream_key": "17912345678901234?s_bl=1"
        }
    });
    // Sem conta cadastrada.
    let (s, v) = c
        .admin(Method::POST, "/api/lives", Some(corpo.clone()))
        .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        v["mensagem"]
            .as_str()
            .unwrap()
            .contains("conta profissional"),
        "{v}"
    );

    // Conta pessoal não é aceita.
    let (s, _) = c.conta_instagram("personal", true).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // Profissional, mas sem Live liberada.
    let (s, _) = c.conta_instagram("creator", false).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = c
        .admin(Method::POST, "/api/lives", Some(corpo.clone()))
        .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // Profissional com Live liberada.
    let (s, _) = c.conta_instagram("business", true).await;
    assert_eq!(s, StatusCode::OK);
    let (s, v) = c.admin(Method::POST, "/api/lives", Some(corpo)).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let ig = alvo(&v, "instagram");
    assert_eq!(ig["status"], "ready");
    assert_eq!(
        ig["rtmp_url"],
        "rtmps://edgetee-upload-gru1.xx.fbcdn.net:443/rtmp/"
    );
}

#[tokio::test]
async fn instagram_recusa_rtmp_sem_tls() {
    let c = Ctx::conectado().await;
    c.conta_instagram("creator", true).await;
    let corpo = json!({
        "title": "IG inseguro",
        "platforms": [],
        "instagram": {"rtmp_url": "rtmp://host/rtmp/", "stream_key": "12345678901"}
    });
    let (s, v) = c.admin(Method::POST, "/api/lives", Some(corpo)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["mensagem"].as_str().unwrap().contains("rtmps://"));
}

// ----------------------------------------------- liberação e encerramento ----

#[tokio::test]
async fn liberacao_manual_e_encerramento() {
    let c = Ctx::conectado().await;
    c.conta_instagram("creator", true).await;
    let corpo = json!({
        "title": "Ao vivo agora",
        "instagram": {"rtmp_url": "rtmps://ig.example:443/rtmp/", "stream_key": "1791234567890"}
    });
    let (_, v) = c.admin(Method::POST, "/api/lives", Some(corpo)).await;
    let id = v["id"].as_str().unwrap().to_string();

    let (s, v) = c
        .admin(Method::POST, &format!("/api/lives/{id}/go-live"), None)
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "live");
    assert_eq!(alvo(&v, "youtube")["status"], "live");
    assert_eq!(alvo(&v, "facebook")["status"], "live");
    assert_eq!(
        alvo(&v, "instagram")["status"],
        "manual",
        "Instagram é liberado no Live Producer"
    );
    assert!(v["went_live_at"].is_string());
    assert_eq!(c.sim.contador("yt_transicao_live"), 1);
    assert_eq!(c.sim.contador("fb_live_now"), 1);

    // Liberar de novo: conflito.
    let (s, _) = c
        .admin(Method::POST, &format!("/api/lives/{id}/go-live"), None)
        .await;
    assert_eq!(s, StatusCode::CONFLICT);

    // No ar, o encoder recebe as chaves completas.
    let (_, enc) = c.encoder().await;
    let l = &enc["lives"][0];
    assert_eq!(l["live_id"], id.as_str());
    assert_eq!(l["status"], "live");
    assert_eq!(l["title"], "Ao vivo agora");
    assert_eq!(l["targets"].as_array().unwrap().len(), 3);
    assert_eq!(alvo(l, "instagram")["stream_key"], "1791234567890");

    let (s, v) = c
        .admin(Method::POST, &format!("/api/lives/{id}/end"), None)
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "ended");
    assert!(
        v["targets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["status"] == "ended")
    );
    assert_eq!(c.sim.contador("yt_transicao_complete"), 1);
    assert_eq!(c.sim.contador("fb_encerrar"), 1);

    let (_, enc) = c.encoder().await;
    assert_eq!(enc["lives"], json!([]), "live encerrada sai do encoder");
    let (s, _) = c
        .admin(Method::POST, &format!("/api/lives/{id}/end"), None)
        .await;
    assert_eq!(s, StatusCode::CONFLICT);

    let (s, ev) = c
        .admin(Method::GET, &format!("/api/lives/{id}/events"), None)
        .await;
    assert_eq!(s, StatusCode::OK);
    let tipos: Vec<_> = ev
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    for t in ["criada", "liberacao", "no_ar", "encerrada"] {
        assert!(tipos.contains(&t), "evento {t} em {tipos:?}");
    }
}

#[tokio::test]
async fn liberacao_automatica_no_horario() {
    let c = Ctx::conectado().await;
    let criar = |titulo: &str, quando: chrono::DateTime<Utc>, auto: bool| json!({"title": titulo, "scheduled_at": quando, "auto_publish": auto});
    // Horário já passou, com auto_publish → o agente libera.
    let (_, vencida) = c
        .admin(
            Method::POST,
            "/api/lives",
            Some(criar("Automática", Utc::now() - Duration::seconds(5), true)),
        )
        .await;
    // Daqui a 1 hora, com auto_publish → ainda não.
    let (_, futura) = c
        .admin(
            Method::POST,
            "/api/lives",
            Some(criar("Mais tarde", Utc::now() + Duration::hours(1), true)),
        )
        .await;
    assert_eq!(futura["status"], "scheduled");
    // Horário passou, SEM auto_publish → fica pronta esperando o comando.
    let (_, manual) = c
        .admin(
            Method::POST,
            "/api/lives",
            Some(criar("Manual", Utc::now() - Duration::seconds(5), false)),
        )
        .await;

    assert_eq!(c.state.agendador.rodada().await.unwrap(), 1);
    let ver = |v: &serde_json::Value| format!("/api/lives/{}", v["id"].as_str().unwrap());
    assert_eq!(
        c.admin(Method::GET, &ver(&vencida), None).await.1["status"],
        "live"
    );
    assert_eq!(
        c.admin(Method::GET, &ver(&futura), None).await.1["status"],
        "scheduled"
    );
    assert_eq!(
        c.admin(Method::GET, &ver(&manual), None).await.1["status"],
        "ready"
    );

    // Rodar de novo não libera duas vezes.
    assert_eq!(c.state.agendador.rodada().await.unwrap(), 0);
    assert_eq!(c.sim.contador("yt_transicao_live"), 1);
}

#[tokio::test]
async fn espera_sinal_do_encoder_e_tenta_de_novo() {
    let c = Ctx::com(
        SimConfig {
            transicoes_sem_sinal: 2,
            ..Default::default()
        },
        |_| {},
    )
    .await;
    c.conectar().await;
    let (_, v) = c
        .admin(
            Method::POST,
            "/api/lives",
            Some(json!({"title": "Sem sinal", "platforms": ["youtube"]})),
        )
        .await;
    let id = v["id"].as_str().unwrap().to_string();
    let (s, v) = c
        .admin(Method::POST, &format!("/api/lives/{id}/go-live"), None)
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "starting");
    assert_eq!(alvo(&v, "youtube")["status"], "waiting_signal");

    c.state.agendador.rodada().await.unwrap(); // 2ª recusa
    c.state.agendador.rodada().await.unwrap(); // aceita
    let (_, v) = c
        .admin(Method::GET, &format!("/api/lives/{id}"), None)
        .await;
    assert_eq!(v["status"], "live", "{v}");
    assert_eq!(c.sim.contador("yt_transicao_sem_sinal"), 2);
}

#[tokio::test]
async fn desiste_de_esperar_sinal_depois_da_janela() {
    let c = Ctx::com(
        SimConfig {
            transicoes_sem_sinal: 1000,
            ..Default::default()
        },
        |cfg| cfg.golive_retry_minutes = 0,
    )
    .await;
    c.conectar().await;
    let (_, v) = c
        .admin(
            Method::POST,
            "/api/lives",
            Some(json!({"title": "Nunca", "platforms": ["youtube"]})),
        )
        .await;
    let id = v["id"].as_str().unwrap().to_string();
    c.admin(Method::POST, &format!("/api/lives/{id}/go-live"), None)
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    c.state.agendador.rodada().await.unwrap();
    let (_, v) = c
        .admin(Method::GET, &format!("/api/lives/{id}"), None)
        .await;
    assert_eq!(v["status"], "error");
    assert!(
        alvo(&v, "youtube")["last_error"]
            .as_str()
            .unwrap()
            .contains("tempo esgotado")
    );
}

#[tokio::test]
async fn falha_da_plataforma_e_refeita_com_prepare() {
    let c = Ctx::conectado().await;
    c.sim.definir_falhas(1.0, (0, 0));
    let (s, v) = c
        .admin(Method::POST, "/api/lives", Some(nova("Plataformas fora")))
        .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(v["status"], "error");
    assert_eq!(alvo(&v, "facebook")["status"], "error");
    let id = v["id"].as_str().unwrap();

    c.sim.definir_falhas(0.0, (0, 0));
    let (s, v) = c
        .admin(Method::POST, &format!("/api/lives/{id}/prepare"), None)
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "ready");
    assert_eq!(alvo(&v, "youtube")["status"], "ready");
    assert_eq!(alvo(&v, "facebook")["status"], "ready");
}

#[tokio::test]
async fn encoder_ignora_lives_distantes_e_com_erro() {
    let c = Ctx::conectado().await;
    let longe = Utc::now() + Duration::days(2);
    c.admin(
        Method::POST,
        "/api/lives",
        Some(json!({"title": "Daqui a 2 dias", "scheduled_at": longe})),
    )
    .await;
    let (_, perto) = c
        .admin(Method::POST, "/api/lives", Some(nova("Agora")))
        .await;
    let (_, enc) = c.encoder().await;
    let lives = enc["lives"].as_array().unwrap();
    assert_eq!(lives.len(), 1);
    let l = &lives[0];
    assert_eq!(l["live_id"], perto["id"]);
    for campo in [
        "live_id",
        "title",
        "description",
        "status",
        "scheduled_at",
        "targets",
    ] {
        assert!(l.get(campo).is_some(), "campo {campo}");
    }
    for t in l["targets"].as_array().unwrap() {
        assert!(!t["rtmp_url"].as_str().unwrap().is_empty());
        assert!(
            !t["stream_key"].as_str().unwrap().starts_with("••"),
            "chave completa"
        );
    }
}

#[tokio::test]
async fn soak_status_sem_execucao() {
    let c = Ctx::novo().await;
    let (s, v) = c.admin(Method::GET, "/api/soak/status", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["ativo"], false);
    assert!(v["ultima_execucao"].is_null());
}

#[tokio::test]
async fn migracoes_podem_rodar_de_novo() {
    let c = Ctx::novo().await;
    sintonia_social::db::migrar(&c.state.db).await.unwrap();
}

// ---------------------------------------------------------------------------
// Programas semanais (recorrências)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn programa_semanal_cria_a_proxima_live_uma_vez_so() {
    // Janela de 8 dias: a próxima ocorrência sempre cabe.
    let c = Ctx::com(SimConfig::default(), |cfg| {
        cfg.recorrencia_antecedencia_horas = 24 * 8
    })
    .await;
    c.conectar().await;
    let (st, r) = c
        .admin(
            Method::POST,
            "/api/recorrencias",
            Some(json!({
                "title": "Jornal da Manhã",
                "description": "Ao vivo",
                "dias": [1, 2, 3, 4, 5, 6, 7],
                "hora": "7:30",
            })),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
    assert_eq!(r["hora"], "07:30");
    assert_eq!(r["ativo"], true);
    assert!(r["proxima"].is_string());
    let rec_id = r["id"].as_str().unwrap().to_string();

    // A criação já gerou a live da próxima ocorrência.
    let (_, lives) = c.admin(Method::GET, "/api/lives", None).await;
    let lives = lives.as_array().unwrap();
    assert_eq!(lives.len(), 1);
    let live = &lives[0];
    assert_eq!(live["recorrencia_id"], rec_id.as_str());
    assert_eq!(live["title"], "Jornal da Manhã");
    assert_eq!(live["auto_publish"], true);
    assert_eq!(live["scheduled_at"], r["proxima"]);
    assert_eq!(alvo(live, "youtube")["status"], "ready");

    // Rodadas seguintes não duplicam.
    c.state.agendador.rodada().await.unwrap();
    c.state.agendador.rodada().await.unwrap();
    let (_, lives) = c.admin(Method::GET, "/api/lives", None).await;
    assert_eq!(lives.as_array().unwrap().len(), 1);

    // Mudar só o título daquela live não cria outra.
    let uri = format!("/api/lives/{}", live["id"].as_str().unwrap());
    let (st, _) = c
        .admin(
            Method::PATCH,
            &uri,
            Some(json!({"title": "Jornal da Manhã — especial"})),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    c.state.agendador.rodada().await.unwrap();
    let (_, lives) = c.admin(Method::GET, "/api/lives", None).await;
    assert_eq!(lives.as_array().unwrap().len(), 1);

    // Pausar: a live futura deixa de entrar no ar sozinha.
    let (st, r) = c
        .admin(
            Method::PATCH,
            &format!("/api/recorrencias/{rec_id}"),
            Some(json!({"ativo": false})),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(r["proxima"].is_null());
    let (_, l) = c.admin(Method::GET, &uri, None).await;
    assert_eq!(l["auto_publish"], false);

    // Apagar: a live continua, sem o vínculo.
    let (st, _) = c
        .admin(Method::DELETE, &format!("/api/recorrencias/{rec_id}"), None)
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, l) = c.admin(Method::GET, &uri, None).await;
    assert!(l["recorrencia_id"].is_null());
    let (_, todas) = c.admin(Method::GET, "/api/recorrencias", None).await;
    assert_eq!(todas.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn programa_semanal_fora_da_janela_ainda_nao_cria_live() {
    // Antecedência de 0 h: nada entra na janela.
    let c = Ctx::com(SimConfig::default(), |cfg| {
        cfg.recorrencia_antecedencia_horas = 0
    })
    .await;
    c.conectar().await;
    let (st, _) = c
        .admin(
            Method::POST,
            "/api/recorrencias",
            Some(json!({"title": "Esporte", "dias": [6], "hora": "15:00"})),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    c.state.agendador.rodada().await.unwrap();
    let (_, lives) = c.admin(Method::GET, "/api/lives", None).await;
    assert_eq!(lives.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn programa_semanal_valida_dias_hora_e_redes() {
    let c = Ctx::conectado().await;
    for corpo in [
        json!({"title": "X", "dias": [], "hora": "10:00"}),
        json!({"title": "X", "dias": [9], "hora": "10:00"}),
        json!({"title": "X", "dias": [1], "hora": "25:00"}),
        json!({"title": "X", "dias": [1], "hora": "10:00", "platforms": ["instagram"]}),
        json!({"title": "", "dias": [1], "hora": "10:00"}),
    ] {
        let (st, r) = c
            .admin(Method::POST, "/api/recorrencias", Some(corpo.clone()))
            .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{corpo} → {r}");
    }
    let (st, _) = c.req(Method::GET, "/api/recorrencias", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}
