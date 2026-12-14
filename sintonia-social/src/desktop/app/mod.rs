//! Janela do app.
//!
//! A interface chama os agentes direto (mesmo processo); cada ação roda no
//! runtime do tokio e devolve um aviso. Os dados são recarregados a cada 3 s
//! ou logo depois de uma ação. As telas (passo a passo) ficam em `telas.rs`.

mod telas;

use std::collections::HashSet;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Timelike, Utc};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke};
use tokio::sync::Notify;

use super::config_local::{self, Pastas};
use super::tema::{self, Paleta};
use crate::agents::auth_token::StatusConta;
use crate::agents::recorrencia::{self, AlteracaoRecorrencia, NovaRecorrencia};
use crate::agents::scheduler_golive::Origem;
use crate::agents::stream_metadata::AlteracaoLive;
use crate::agents::stream_metadata::{DestinoInstagram, NovaLive};
use crate::models::{
    InstagramAccount, LiveStatus, LiveView, Platform, RecorrenciaView, TargetStatus,
};
use crate::platforms::instagram::{MSG_PRE_REQUISITO, TIPOS_CONTA};
use crate::repo;
use crate::state::AppState;
use crate::util::mascarar;

const ICONE_PNG: &[u8] = include_bytes!("../../../assets/icones/icone-128.png");
const RECARREGAR: Duration = Duration::from_secs(3);
const FORMATO_DATA: &str = "%d/%m/%Y %H:%M";

#[derive(Debug, Clone)]
pub enum EstadoServidor {
    Iniciando,
    NoAr(SocketAddr),
    Falhou(String),
}

/// O que a tela mostra (preenchido pelo laço de recarga).
#[derive(Default)]
struct Dados {
    lives: Vec<LiveView>,
    contas: Vec<StatusConta>,
    instagram: Option<InstagramAccount>,
    recorrencias: Vec<RecorrenciaView>,
    erro_carga: Option<String>,
    carregado: bool,
    avisos: Vec<Aviso>,
    em_andamento: usize,
    abrir_url: Option<String>,
}

struct Aviso {
    texto: String,
    ok: bool,
    quando: Instant,
}

/// Ponte entre a janela (thread da interface) e o runtime do tokio.
#[derive(Clone)]
pub struct Ponte {
    rt: tokio::runtime::Handle,
    ctx: egui::Context,
    state: AppState,
    dados: Arc<Mutex<Dados>>,
    recarregar: Arc<Notify>,
}

fn travar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Ponte {
    pub fn new(rt: tokio::runtime::Handle, ctx: egui::Context, state: AppState) -> Self {
        let p = Self {
            rt,
            ctx,
            state,
            dados: Arc::default(),
            recarregar: Arc::new(Notify::new()),
        };
        p.iniciar_recarga();
        p
    }

    fn iniciar_recarga(&self) {
        let p = self.clone();
        self.rt.spawn(async move {
            loop {
                let r = carregar(&p.state).await;
                {
                    let mut d = travar(&p.dados);
                    match r {
                        Ok(c) => {
                            d.lives = c.lives;
                            d.contas = c.contas;
                            d.instagram = c.instagram;
                            d.recorrencias = c.recorrencias;
                            d.erro_carga = None;
                        }
                        Err(e) => d.erro_carga = Some(e),
                    }
                    d.carregado = true;
                }
                p.ctx.request_repaint();
                tokio::select! {
                    _ = tokio::time::sleep(RECARREGAR) => {}
                    _ = p.recarregar.notified() => {}
                }
            }
        });
    }

    /// Roda uma ação no runtime e mostra o resultado como aviso.
    fn acao<F>(&self, fut: F)
    where
        F: Future<Output = Result<String, String>> + Send + 'static,
    {
        travar(&self.dados).em_andamento += 1;
        let p = self.clone();
        self.rt.spawn(async move {
            let r = fut.await;
            {
                let mut d = travar(&p.dados);
                d.em_andamento = d.em_andamento.saturating_sub(1);
                let (texto, ok) = match r {
                    Ok(t) => (t, true),
                    Err(e) => (e, false),
                };
                if !ok {
                    tracing::warn!(erro = %texto, "ação da janela falhou");
                }
                d.avisos.push(Aviso {
                    texto,
                    ok,
                    quando: Instant::now(),
                });
            }
            p.recarregar.notify_one();
            p.ctx.request_repaint();
        });
    }
}

struct Carga {
    lives: Vec<LiveView>,
    contas: Vec<StatusConta>,
    instagram: Option<InstagramAccount>,
    recorrencias: Vec<RecorrenciaView>,
}

async fn carregar(s: &AppState) -> Result<Carga, String> {
    let e = |e: crate::error::AppError| e.to_string();
    let resumo = repo::listar(&s.db, None, 60).await.map_err(e)?;
    let mut lives = Vec::with_capacity(resumo.len());
    for l in resumo {
        // A janela é local e do operador: chave completa para copiar.
        lives.push(repo::view(&s.db, &l.id, true).await.map_err(e)?);
    }
    Ok(Carga {
        lives,
        contas: s.auth.status().await.map_err(e)?,
        instagram: repo::instagram(&s.db).await.map_err(e)?,
        recorrencias: recorrencia::listar(&s.db).await.map_err(e)?,
    })
}

// ---------------------------------------------------------------------------
// Estado da janela
// ---------------------------------------------------------------------------

/// Janelinhas por cima da tela.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Dialogo {
    Encoder,
    Ajustes,
    Encerrar {
        id: String,
        titulo: String,
    },
    /// Mudar título/descrição (e Instagram) de uma live que ainda não começou.
    EditarLive {
        id: String,
    },
    /// Mudar um programa semanal.
    EditarPrograma {
        id: String,
    },
    ApagarPrograma {
        id: String,
        titulo: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quando {
    Agora,
    Agendar,
    /// Toda semana, nos dias marcados.
    Semanal,
}

/// Campos do diálogo de edição (live ou programa semanal).
#[derive(Default)]
struct FormEdicao {
    titulo: String,
    descricao: String,
    ig_url: String,
    ig_chave: String,
    dias: [bool; 7],
    hora: String,
    sozinha: bool,
    /// Visibilidade no YouTube (`public`, `unlisted`, `private`).
    privacidade: String,
}

struct FormLive {
    titulo: String,
    descricao: String,
    quando: Quando,
    dia: String,
    hora: String,
    /// Toda semana: seg..dom.
    dias: [bool; 7],
    sozinha: bool,
    youtube: bool,
    facebook: bool,
    instagram: bool,
    ig_url: String,
    ig_chave: String,
    /// Visibilidade no YouTube (`public`, `unlisted`, `private`).
    privacidade: String,
}

impl FormLive {
    fn novo() -> Self {
        // Próxima meia hora cheia.
        let agora = Local::now();
        let min = if agora.minute() < 30 { 30 } else { 60 };
        let sugestao = agora
            .with_minute(0)
            .unwrap_or(agora)
            .with_second(0)
            .unwrap_or(agora)
            + chrono::Duration::minutes(min);
        Self {
            titulo: String::new(),
            descricao: String::new(),
            quando: Quando::Agora,
            dia: sugestao.format("%d/%m/%Y").to_string(),
            hora: sugestao.format("%H:%M").to_string(),
            dias: [true, true, true, true, true, false, false],
            sozinha: true,
            youtube: true,
            facebook: true,
            instagram: false,
            ig_url: String::new(),
            ig_chave: String::new(),
            privacidade: "public".into(),
        }
    }
}

struct FormInstagram {
    usuario: String,
    tipo: String,
    live: bool,
    carregado: bool,
}

/// Campos editáveis do arquivo de configuração.
const CAMPOS_CONFIG: [(&str, &str, bool); 8] = [
    ("GOOGLE_CLIENT_ID", "Google: Client ID", false),
    ("GOOGLE_CLIENT_SECRET", "Google: Client secret", true),
    ("META_APP_ID", "Meta: App ID", false),
    ("META_APP_SECRET", "Meta: App secret", true),
    ("FACEBOOK_PAGE_ID", "Facebook: ID da Página", false),
    ("BIND_ADDR", "Endereço da API (ex.: 127.0.0.1:8787)", false),
    ("PUBLIC_BASE_URL", "Endereço público (para o login)", false),
    (
        crate::desktop::navegador::VARIAVEL,
        "Navegador do Instagram (opcional; vazio = acha o Chrome/Edge)",
        false,
    ),
];

pub struct SocialApp {
    ponte: Ponte,
    servidor: Arc<Mutex<EstadoServidor>>,
    pastas: Pastas,
    escuro: bool,
    marca: Option<egui::TextureHandle>,
    dialogo: Option<Dialogo>,
    form: FormLive,
    form_ig: FormInstagram,
    token_facebook: String,
    config: Vec<String>,
    config_alterada: bool,
    mostrar_chave_encoder: bool,
    /// Passo aberto (1, 2 ou 3).
    passo: u8,
    edicao: FormEdicao,
    /// Lives em que o operador já apertou "Transmitir ao vivo" no Instagram.
    ig_feito: HashSet<String>,
    /// Lives que já piscaram a janela pedindo o clique do Instagram.
    ig_alertado: HashSet<String>,
}

impl SocialApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        ponte: Ponte,
        servidor: Arc<Mutex<EstadoServidor>>,
        pastas: Pastas,
    ) -> Self {
        let env = config_local::ler_env(&pastas.arquivo_env());
        let escuro = config_local::valor(&env, "APP_TEMA").as_deref() != Some("claro");
        cc.egui_ctx.set_fonts(tema::fontes());
        tema::aplicar(&cc.egui_ctx, escuro);
        let marca = eframe::icon_data::from_png_bytes(ICONE_PNG).ok().map(|i| {
            cc.egui_ctx.load_texture(
                "marca",
                egui::ColorImage::from_rgba_unmultiplied(
                    [i.width as usize, i.height as usize],
                    &i.rgba,
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        let config = CAMPOS_CONFIG
            .iter()
            .map(|(k, _, _)| config_local::valor(&env, k).unwrap_or_default())
            .collect();
        Self {
            ponte,
            servidor,
            pastas,
            escuro,
            marca,
            dialogo: None,
            form: FormLive::novo(),
            form_ig: FormInstagram {
                usuario: String::new(),
                tipo: "creator".into(),
                live: false,
                carregado: false,
            },
            token_facebook: String::new(),
            config,
            config_alterada: false,
            mostrar_chave_encoder: false,
            passo: 1,
            edicao: FormEdicao::default(),
            ig_feito: HashSet::new(),
            ig_alertado: HashSet::new(),
        }
    }

    fn p(&self) -> Paleta {
        tema::paleta(self.escuro)
    }

    fn estado_servidor(&self) -> EstadoServidor {
        travar(&self.servidor).clone()
    }

    /// Endereço local para abrir no navegador / colar no encoder.
    fn base_local(&self) -> String {
        let mut a = self.ponte.state.cfg.bind_addr;
        if a.ip().is_unspecified() {
            a.set_ip([127, 0, 0, 1].into());
        }
        format!("http://{a}")
    }

    fn lives(&self) -> (Vec<LiveView>, bool) {
        let d = travar(&self.ponte.dados);
        let mut v = d.lives.clone();
        ordenar(&mut v);
        (v, d.carregado)
    }

    fn contas(&self) -> Vec<StatusConta> {
        travar(&self.ponte.dados).contas.clone()
    }

    fn conectada(&self, p: Platform) -> bool {
        if p == Platform::Instagram {
            let d = travar(&self.ponte.dados);
            return crate::platforms::instagram::validar_conta(d.instagram.as_ref()).is_ok();
        }
        self.contas()
            .iter()
            .any(|c| c.platform == p && c.conectado && !c.precisa_reconectar)
    }

    /// Abre o Instagram na janela própria do app (Chrome/Edge com perfil
    /// separado e login salvo). Sem Chrome/Edge, abre no navegador padrão.
    fn abrir_instagram(&self, ctx: &egui::Context) {
        let perfil = self.pastas.perfil_instagram();
        match crate::desktop::navegador::abrir(&perfil, crate::desktop::navegador::INSTAGRAM) {
            Ok(true) => self.avisar(
                "Instagram aberto na janela do Sintonia Social (o login fica salvo nela).",
                true,
            ),
            Ok(false) => {
                ctx.open_url(egui::OpenUrl::new_tab(crate::desktop::navegador::INSTAGRAM));
                self.avisar(
                    "Não achei o Chrome nem o Edge: abri no navegador padrão (o login não fica separado).",
                    false,
                );
            }
            Err(e) => {
                ctx.open_url(egui::OpenUrl::new_tab(crate::desktop::navegador::INSTAGRAM));
                self.avisar(
                    format!(
                        "Não deu para abrir a janela do Instagram ({e}); abri no navegador padrão."
                    ),
                    false,
                );
            }
        }
    }

    fn avisar(&self, texto: impl Into<String>, ok: bool) {
        travar(&self.ponte.dados).avisos.push(Aviso {
            texto: texto.into(),
            ok,
            quando: Instant::now(),
        });
    }

    fn salvar_pref(&self, chave: &str, valor: &str) {
        let _ = config_local::gravar_chaves(&self.pastas.arquivo_env(), &[(chave, valor)]);
    }

    // -------------------------------------------------------------- Ações

    fn entrar_no_ar(&self, id: &str) {
        let s = self.ponte.state.clone();
        let id = id.to_string();
        self.ponte.acao(async move {
            let v = s
                .agendador
                .ir_ao_vivo(&id, Origem::Manual)
                .await
                .map_err(erro)?;
            Ok(match v.status {
                LiveStatus::Live => format!("“{}” está no ar.", v.title),
                _ => format!(
                    "“{}”: pedido enviado. Confira se o encoder já está transmitindo.",
                    v.title
                ),
            })
        });
    }

    fn encerrar(&self, id: &str) {
        let s = self.ponte.state.clone();
        let id = id.to_string();
        self.ponte.acao(async move {
            let v = s.agendador.encerrar(&id).await.map_err(erro)?;
            Ok(format!("“{}” foi encerrada.", v.title))
        });
    }

    fn tentar_de_novo(&self, id: &str) {
        let s = self.ponte.state.clone();
        let id = id.to_string();
        self.ponte.acao(async move {
            s.metadados.preparar(&id).await.map_err(erro)?;
            Ok("Pronto, tentei preparar de novo.".into())
        });
    }

    fn criar_live(&mut self) -> bool {
        let f = &self.form;
        let mut plataformas = Vec::new();
        if f.youtube {
            plataformas.push(Platform::Youtube);
        }
        if f.facebook {
            plataformas.push(Platform::Facebook);
        }
        let s = self.ponte.state.clone();
        if f.quando == Quando::Semanal {
            let nova = NovaRecorrencia {
                title: f.titulo.trim().to_string(),
                description: f.descricao.trim().to_string(),
                dias: dias_marcados(&f.dias),
                hora: f.hora.trim().to_string(),
                platforms: Some(plataformas),
                auto_publish: f.sozinha,
                privacy: Some(f.privacidade.clone()),
            };
            self.ponte.acao(async move {
                let r = recorrencia::criar(&s.db, &s.cfg, nova)
                    .await
                    .map_err(erro)?;
                recorrencia::gerar(&s.db, &s.cfg, &s.metadados)
                    .await
                    .map_err(erro)?;
                Ok(format!(
                    "Programa “{}” criado: {}.",
                    r.title,
                    recorrencia::descrever(&r.dias, &r.hora)
                ))
            });
            self.form = FormLive::novo();
            return true;
        }
        let horario = match f.quando {
            Quando::Agendar => match ler_horario(&format!("{} {}", f.dia.trim(), f.hora.trim())) {
                Ok(h) => h,
                Err(e) => {
                    self.avisar(e, false);
                    return false;
                }
            },
            _ => None,
        };
        let nova = NovaLive {
            title: f.titulo.trim().to_string(),
            description: f.descricao.trim().to_string(),
            scheduled_at: horario,
            auto_publish: f.sozinha && horario.is_some(),
            privacy: Some(f.privacidade.clone()),
            platforms: Some(plataformas),
            instagram: f.instagram.then(|| DestinoInstagram {
                rtmp_url: f.ig_url.trim().to_string(),
                stream_key: f.ig_chave.trim().to_string(),
            }),
            ocorrencia: None,
        };
        self.ponte.acao(async move {
            let v = s.metadados.criar(nova).await.map_err(erro)?;
            Ok(format!("Live “{}” criada.", v.title))
        });
        self.form = FormLive::novo();
        true
    }

    /// "Usar de novo": copia título, descrição e redes de uma live para o
    /// formulário (passo 2).
    fn usar_de_novo(&mut self, l: &LiveView) {
        let mut f = FormLive::novo();
        f.titulo = l.title.clone();
        f.descricao = l.description.clone();
        let tem = |p: Platform| l.targets.iter().any(|t| t.platform == p);
        f.youtube = tem(Platform::Youtube);
        f.facebook = tem(Platform::Facebook);
        f.instagram = tem(Platform::Instagram);
        f.privacidade = l.privacy.clone();
        self.form = f;
        self.passo = 2;
    }

    fn abrir_edicao_live(&mut self, l: &LiveView) {
        let ig = l.targets.iter().find(|t| t.platform == Platform::Instagram);
        self.edicao = FormEdicao {
            titulo: l.title.clone(),
            descricao: l.description.clone(),
            ig_url: ig.and_then(|t| t.rtmp_url.clone()).unwrap_or_default(),
            ig_chave: ig.and_then(|t| t.stream_key.clone()).unwrap_or_default(),
            privacidade: l.privacy.clone(),
            ..Default::default()
        };
        self.dialogo = Some(Dialogo::EditarLive { id: l.id.clone() });
    }

    fn abrir_edicao_programa(&mut self, r: &RecorrenciaView) {
        let mut dias = [false; 7];
        for d in &r.dias {
            if let Some(x) = dias.get_mut((*d as usize).saturating_sub(1)) {
                *x = true;
            }
        }
        self.edicao = FormEdicao {
            titulo: r.title.clone(),
            descricao: r.description.clone(),
            dias,
            hora: r.hora.clone(),
            sozinha: r.auto_publish,
            privacidade: r.privacy.clone(),
            ..Default::default()
        };
        self.dialogo = Some(Dialogo::EditarPrograma { id: r.id.clone() });
    }

    fn salvar_live(&self, id: &str) {
        let e = &self.edicao;
        let alteracao = AlteracaoLive {
            title: Some(e.titulo.trim().to_string()),
            description: Some(e.descricao.trim().to_string()),
            privacy: (!e.privacidade.is_empty()).then(|| e.privacidade.clone()),
            instagram: (!e.ig_url.trim().is_empty()).then(|| DestinoInstagram {
                rtmp_url: e.ig_url.trim().to_string(),
                stream_key: e.ig_chave.trim().to_string(),
            }),
            ..Default::default()
        };
        let s = self.ponte.state.clone();
        let id = id.to_string();
        self.ponte.acao(async move {
            let v = s.metadados.atualizar(&id, alteracao).await.map_err(erro)?;
            Ok(format!("“{}” atualizada.", v.title))
        });
    }

    fn salvar_programa(&self, id: &str) {
        let e = &self.edicao;
        let alteracao = AlteracaoRecorrencia {
            title: Some(e.titulo.trim().to_string()),
            description: Some(e.descricao.trim().to_string()),
            dias: Some(dias_marcados(&e.dias)),
            hora: Some(e.hora.trim().to_string()),
            auto_publish: Some(e.sozinha),
            privacy: (!e.privacidade.is_empty()).then(|| e.privacidade.clone()),
            ..Default::default()
        };
        self.alterar_programa(
            id,
            alteracao,
            "Programa atualizado (vale para as próximas lives).",
        );
    }

    fn alterar_programa(&self, id: &str, a: AlteracaoRecorrencia, msg: &'static str) {
        let s = self.ponte.state.clone();
        let id = id.to_string();
        self.ponte.acao(async move {
            recorrencia::alterar(&s.db, &id, a).await.map_err(erro)?;
            recorrencia::gerar(&s.db, &s.cfg, &s.metadados)
                .await
                .map_err(erro)?;
            Ok(msg.to_string())
        });
    }

    fn apagar_programa(&self, id: &str) {
        let s = self.ponte.state.clone();
        let id = id.to_string();
        self.ponte.acao(async move {
            recorrencia::apagar(&s.db, &id).await.map_err(erro)?;
            Ok("Programa apagado. As lives já criadas continuam na lista, sem entrar no ar sozinhas.".into())
        });
    }
}

/// Botões seg..dom para marcar os dias da semana.
fn seletor_dias(ui: &mut egui::Ui, dias: &mut [bool; 7]) {
    ui.horizontal(|ui| {
        ui.label("Dias");
        for (i, nome) in recorrencia::NOMES_DIAS.iter().enumerate() {
            let r =
                ui.add(egui::Button::selectable(dias[i], *nome).min_size(egui::vec2(44.0, 28.0)));
            if r.clicked() {
                dias[i] = !dias[i];
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(36.0);
        for (rotulo, marcar) in [
            ("seg a sex", [true, true, true, true, true, false, false]),
            ("todo dia", [true; 7]),
            (
                "fim de semana",
                [false, false, false, false, false, true, true],
            ),
        ] {
            if ui.small_button(rotulo).clicked() {
                *dias = marcar;
            }
        }
    });
}

/// [seg..dom] marcados → [1..7].
fn dias_marcados(d: &[bool; 7]) -> Vec<u8> {
    (1..=7u8).filter(|i| d[(*i - 1) as usize]).collect()
}

// ---------------------------------------------------------------------------
// Pecinhas visuais
// ---------------------------------------------------------------------------

/// No ar primeiro; depois a próxima a entrar; encerradas no fim.
fn ordenar(v: &mut [LiveView]) {
    v.sort_by_key(|l| {
        let grupo = match l.status {
            LiveStatus::Live | LiveStatus::Starting => 0,
            LiveStatus::Error => 1,
            LiveStatus::Scheduled | LiveStatus::Ready => 2,
            LiveStatus::Ended => 3,
        };
        let quando = l.scheduled_at.unwrap_or(l.created_at).timestamp();
        (grupo, if grupo == 3 { -quando } else { quando })
    });
}

fn cartao<R>(ui: &mut egui::Ui, p: Paleta, conteudo: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new()
        .fill(p.painel)
        .stroke(Stroke::new(1.0, p.borda))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            conteudo(ui)
        })
        .inner
}

/// Bolinha colorida (desenhada: não depende de fonte).
fn bolinha(ui: &mut egui::Ui, cor: Color32, raio: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(raio * 2.0, raio * 2.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), raio, cor);
}

/// Etiqueta arredondada. `cheia` = fundo colorido (NO AR).
fn etiqueta(ui: &mut egui::Ui, texto: &str, cor: Color32, cheia: bool) {
    let (fundo, letra) = if cheia {
        (cor, Color32::WHITE)
    } else {
        (cor.gamma_multiply(0.14), cor)
    };
    Frame::new()
        .fill(fundo)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(texto).font(tema::forte(12.5)).color(letra));
        });
}

/// Botão cheio (ação principal).
/// Tira a URL do servidor e a chave do que foi colado do Instagram. Aceita
/// os dois juntos (em linhas separadas ou com espaço) ou a URL completa com a
/// chave no fim (`rtmps://...:443/rtmp/<chave>`).
fn separar_instagram(texto: &str) -> Option<(String, String)> {
    let partes: Vec<&str> = texto
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|p| p.trim_matches(|c: char| c == '"' || c == '\''))
        .filter(|p| !p.is_empty())
        .collect();
    let url = *partes.iter().find(|p| p.starts_with("rtmp"))?;
    if let Some(chave) = partes.iter().find(|p| !p.starts_with("rtmp")) {
        return Some((url.to_string(), chave.to_string()));
    }
    let i = url.find("/rtmp/")? + "/rtmp/".len();
    let (base, chave) = url.split_at(i);
    (!chave.is_empty()).then(|| (base.to_string(), chave.to_string()))
}

/// Campos "URL do servidor" e "Chave" do Instagram. Colar tudo junto em
/// qualquer um dos dois já separa sozinho.
/// `true` = o operador pediu para abrir o Instagram.
fn campos_instagram(ui: &mut egui::Ui, p: Paleta, url: &mut String, chave: &mut String) -> bool {
    explicacao(
        ui,
        p,
        "No Instagram: Criar (+) > Vídeo ao vivo. Dê o título e avance: copie a URL e a \
         chave (pode colar as duas juntas no primeiro campo). A chave muda a cada live.",
    );
    let abrir = ui.button("Abrir o Instagram para copiar").clicked();
    // Só separa quando o texto entrou de uma vez (colado): quem digita a URL
    // letra por letra não tem a chave "roubada" no meio.
    let (antes_url, antes_chave) = (url.chars().count(), chave.chars().count());
    ui.add(
        egui::TextEdit::singleline(url)
            .hint_text("URL do servidor (rtmps://...) ou URL e chave juntas")
            .desired_width(f32::INFINITY),
    );
    ui.add(
        egui::TextEdit::singleline(chave)
            .hint_text("Chave de transmissão")
            .password(true)
            .desired_width(f32::INFINITY),
    );
    let colado = |texto: &str, antes: usize| texto.chars().count() > antes + 1;
    let candidato = if colado(url, antes_url) {
        Some(url.clone())
    } else if colado(chave, antes_chave) {
        Some(chave.clone())
    } else {
        None
    };
    if let Some((u, c)) = candidato.as_deref().and_then(separar_instagram) {
        *url = u;
        *chave = c;
    }
    if !url.trim().is_empty() && !chave.trim().is_empty() {
        let fim: String = chave
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        ui.label(
            RichText::new(format!("Pronto: servidor e chave (…{fim}) preenchidos."))
                .color(p.verde)
                .size(12.5),
        );
    }
    abrir
}

/// Público / Não listado / Privado no YouTube. O app reaplica essa escolha na
/// hora de entrar no ar.
fn seletor_privacidade(ui: &mut egui::Ui, p: Paleta, privacidade: &mut String) {
    ui.label(RichText::new("Visibilidade no YouTube").font(tema::forte(14.0)));
    ui.horizontal(|ui| {
        for (valor, nome) in [
            ("public", "Pública"),
            ("unlisted", "Não listada"),
            ("private", "Privada"),
        ] {
            ui.radio_value(privacidade, valor.to_string(), nome);
            ui.add_space(8.0);
        }
    });
    explicacao(
        ui,
        p,
        "Na hora de entrar no ar o app deixa a live assim, mesmo que o YouTube tenha deixado privada.",
    );
}

fn botao_principal(ui: &mut egui::Ui, texto: &str, cor: Color32, altura: f32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(texto)
                .font(tema::forte(altura * 0.38))
                .color(Color32::WHITE),
        )
        .fill(cor)
        .corner_radius(CornerRadius::same(8))
        .min_size(egui::vec2(altura * 3.2, altura)),
    )
}

fn titulo_secao(ui: &mut egui::Ui, texto: &str) {
    ui.label(RichText::new(texto).font(tema::titulo(17.0)));
    ui.add_space(2.0);
}

fn explicacao(ui: &mut egui::Ui, p: Paleta, texto: &str) {
    ui.label(RichText::new(texto).color(p.texto_fraco));
}

/// Situação da live em palavras simples.
fn situacao_live(l: &LiveView, p: Paleta) -> (&'static str, Color32, bool) {
    match l.status {
        LiveStatus::Scheduled => ("Agendada", p.azul, false),
        LiveStatus::Ready => ("Pronta", p.verde, false),
        LiveStatus::Starting => ("Entrando no ar…", p.ambar, false),
        LiveStatus::Live => ("NO AR", p.vermelho, true),
        LiveStatus::Ended => ("Encerrada", p.texto_mais_fraco, false),
        LiveStatus::Error => ("Precisa de atenção", p.vermelho, false),
    }
}

/// Situação de cada rede em palavras simples.
fn situacao_destino(s: TargetStatus, p: Paleta) -> (&'static str, Color32) {
    match s {
        TargetStatus::Pending => ("preparando", p.texto_mais_fraco),
        TargetStatus::Ready => ("pronto", p.verde),
        TargetStatus::WaitingSignal => ("esperando o sinal do encoder", p.ambar),
        TargetStatus::Live => ("no ar", p.vermelho),
        TargetStatus::Manual => ("aperte Transmitir no Instagram", p.ambar),
        TargetStatus::Ended => ("encerrado", p.texto_mais_fraco),
        TargetStatus::Error => ("com problema", p.vermelho),
    }
}

/// "hoje às 15:00", "amanhã às 9:30", "sex 19/12 às 20:00".
fn quando_texto(d: DateTime<Utc>) -> String {
    let d = d.with_timezone(&Local);
    let hoje = Local::now().date_naive();
    let dia = d.date_naive();
    let hora = d.format("%H:%M");
    if dia == hoje {
        format!("hoje às {hora}")
    } else if Some(dia) == hoje.succ_opt() {
        format!("amanhã às {hora}")
    } else if Some(dia) == hoje.pred_opt() {
        format!("ontem às {hora}")
    } else {
        format!("{} às {hora}", d.format("%d/%m"))
    }
}

/// Frase de horário/liberação da live.
fn frase_horario(l: &LiveView) -> String {
    match (l.status, l.scheduled_at) {
        (LiveStatus::Live | LiveStatus::Starting, _) => match l.went_live_at {
            Some(d) => format!("no ar desde {}", quando_texto(d)),
            None => "entrando no ar".into(),
        },
        (LiveStatus::Ended, _) => l
            .ended_at
            .map(|d| format!("encerrada {}", quando_texto(d)))
            .unwrap_or_default(),
        (_, Some(h)) if l.auto_publish => format!("entra no ar sozinha {}", quando_texto(h)),
        (_, Some(h)) => format!(
            "marcada para {} (você aperta Entrar no ar)",
            quando_texto(h)
        ),
        (_, None) => "sem horário: você aperta Entrar no ar".into(),
    }
}

/// Tempo no ar "00:12:34".
fn cronometro(l: &LiveView) -> Option<String> {
    let d = l.went_live_at?;
    let s = (Utc::now() - d).num_seconds().max(0);
    Some(format!(
        "{:02}:{:02}:{:02}",
        s / 3600,
        (s / 60) % 60,
        s % 60
    ))
}

#[cfg(test)]
fn data_local(d: DateTime<Utc>) -> String {
    d.with_timezone(&Local).format(FORMATO_DATA).to_string()
}

/// "dd/mm/aaaa hh:mm" no horário local → UTC. Vazio = sem horário.
fn ler_horario(s: &str) -> Result<Option<DateTime<Utc>>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let n = NaiveDateTime::parse_from_str(s, FORMATO_DATA).map_err(|_| {
        format!(
            "Data ou hora inválida. Use dia dd/mm/aaaa e hora hh:mm (ex.: {}).",
            Local::now().format(FORMATO_DATA)
        )
    })?;
    Local
        .from_local_datetime(&n)
        .earliest()
        .map(|d| Some(d.with_timezone(&Utc)))
        .ok_or_else(|| "Esse horário não existe no fuso local.".to_string())
}

fn erro(e: crate::error::AppError) -> String {
    e.to_string()
}

fn nome_tipo(t: &str) -> &'static str {
    match t {
        "creator" => "Criador de Conteúdo",
        "business" => "Comercial",
        _ => "—",
    }
}

// ---------------------------------------------------------------------------
// Janela
// ---------------------------------------------------------------------------

impl eframe::App for SocialApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(url) = travar(&self.ponte.dados).abrir_url.take() {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        let p = self.p();

        egui::Panel::bottom("avisos")
            .frame(
                Frame::new()
                    .fill(p.painel)
                    .stroke(Stroke::new(1.0, p.borda))
                    .inner_margin(Margin::symmetric(16, 7)),
            )
            .show(ui, |ui| self.rodape(ui));

        self.faixa_instagram(ui);
        self.tela_passos(ui);

        self.dialogos(&ctx);
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

impl SocialApp {
    /// Marca padrão do Sintonia: ícone + "Sintonia" (Space Grotesk) e
    /// "Social" embaixo — igual ao Teleprompter e ao Stream.
    fn marca(&self, ui: &mut egui::Ui, tamanho: f32) {
        let p = self.p();
        ui.horizontal(|ui| {
            if let Some(t) = &self.marca {
                ui.add(
                    egui::Image::new(t)
                        .fit_to_exact_size(egui::Vec2::splat(tamanho))
                        .corner_radius(tamanho * 0.22),
                );
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("Sintonia")
                        .font(tema::titulo(tamanho * 0.48))
                        .color(p.texto),
                );
                ui.label(
                    RichText::new("Social")
                        .size(tamanho * 0.32)
                        .color(p.texto_mais_fraco),
                );
            });
        });
    }

    /// Rodapé: situação da conexão com o encoder e o último aviso.
    fn rodape(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        ui.horizontal(|ui| {
            match self.estado_servidor() {
                EstadoServidor::Iniciando => {
                    bolinha(ui, p.ambar, 4.0);
                    ui.label(RichText::new("Ligando…").color(p.texto_fraco));
                }
                EstadoServidor::NoAr(_) => {
                    bolinha(ui, p.verde, 4.0);
                    ui.label(RichText::new("Pronto para o encoder").color(p.texto_fraco));
                }
                EstadoServidor::Falhou(m) => {
                    bolinha(ui, p.vermelho, 4.0);
                    ui.label(
                        RichText::new(format!("O encoder não consegue falar com o app: {m}"))
                            .color(p.vermelho),
                    );
                }
            }
            ui.separator();
            let mut d = travar(&self.ponte.dados);
            d.avisos
                .retain(|a| a.quando.elapsed() < Duration::from_secs(if a.ok { 6 } else { 20 }));
            if d.em_andamento > 0 {
                ui.spinner();
            }
            if let Some(e) = &d.erro_carga {
                ui.colored_label(p.vermelho, format!("Erro ao ler os dados: {e}"));
            } else if let Some(a) = d.avisos.last() {
                ui.colored_label(if a.ok { p.verde } else { p.vermelho }, &a.texto);
            }
        });
    }

    /// Linha com as redes da live: bolinha + nome + situação.
    fn redes_da_live(&self, ui: &mut egui::Ui, l: &LiveView, detalhado: bool) {
        let p = self.p();
        ui.horizontal_wrapped(|ui| {
            for t in &l.targets {
                let (txt, cor) = situacao_destino(t.status, p);
                bolinha(ui, cor, 4.5);
                if detalhado {
                    ui.label(RichText::new(format!("{}: {txt}", t.platform.nome())));
                    ui.add_space(10.0);
                } else {
                    ui.label(t.platform.nome());
                    ui.add_space(6.0);
                }
            }
        });
    }

    // ------------------------------------------------------------ Diálogos

    fn dialogos(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialogo.clone() else {
            return;
        };
        let p = self.p();
        let altura = ctx.content_rect().height() * 0.75;
        let mut fechar = false;
        let r = egui::Modal::new(egui::Id::unique("dialogo")).show(ctx, |ui| {
            ui.set_width(560.0);
            match &d {
                Dialogo::Encerrar { id, titulo } => {
                    ui.label(RichText::new("Encerrar a live?").font(tema::titulo(20.0)));
                    ui.add_space(4.0);
                    ui.label(format!(
                        "“{titulo}” sai do ar no YouTube e no Facebook. Não dá para desfazer."
                    ));
                    explicacao(ui, p, "No Instagram, encerre também no próprio Instagram.");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if botao_principal(ui, "Sim, encerrar", p.vermelho, 34.0).clicked() {
                            self.encerrar(id);
                            fechar = true;
                        }
                        if ui.button("Não, continuar no ar").clicked() {
                            fechar = true;
                        }
                    });
                }
                Dialogo::ApagarPrograma { id, titulo } => {
                    ui.label(RichText::new("Apagar o programa?").font(tema::titulo(20.0)));
                    ui.add_space(4.0);
                    ui.label(format!("“{titulo}” deixa de criar lives toda semana."));
                    explicacao(
                        ui,
                        p,
                        "A live que já foi criada continua na lista, mas não entra mais no ar sozinha.",
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if botao_principal(ui, "Sim, apagar", p.vermelho, 34.0).clicked() {
                            self.apagar_programa(id);
                            fechar = true;
                        }
                        if ui.button("Não").clicked() {
                            fechar = true;
                        }
                    });
                }
                outro => {
                    let titulo = match outro {
                        Dialogo::Encoder => "Dados para o encoder",
                        Dialogo::EditarLive { .. } => "Editar a live",
                        Dialogo::EditarPrograma { .. } => "Editar o programa semanal",
                        _ => "Ajustes",
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(titulo).font(tema::titulo(20.0)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Fechar").clicked() {
                                fechar = true;
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(altura)
                        .min_scrolled_height(altura.min(480.0))
                        .show(ui, |ui| match outro {
                            Dialogo::Encoder => self.conteudo_encoder(ui),
                            Dialogo::EditarLive { id } => {
                                if self.conteudo_editar_live(ui, id) {
                                    fechar = true;
                                }
                            }
                            Dialogo::EditarPrograma { id } => {
                                if self.conteudo_editar_programa(ui, id) {
                                    fechar = true;
                                }
                            }
                            _ => self.conteudo_ajustes(ui),
                        });
                }
            }
        });
        if fechar || r.should_close() {
            self.dialogo = None;
        }
    }

    /// Editar título/descrição de uma live que ainda não começou. `true` = salvou.
    fn conteudo_editar_live(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let p = self.p();
        let (lives, _) = self.lives();
        let Some(l) = lives.iter().find(|l| l.id == id) else {
            explicacao(ui, p, "Essa live não existe mais.");
            return false;
        };
        let com_instagram = l.targets.iter().any(|t| t.platform == Platform::Instagram);
        let com_youtube = l.targets.iter().any(|t| t.platform == Platform::Youtube);
        let mut abrir_ig = false;
        explicacao(
            ui,
            p,
            "A mudança vai para o YouTube e o Facebook na hora. O horário continua o mesmo.",
        );
        ui.add_space(4.0);
        let e = &mut self.edicao;
        ui.label(RichText::new("Nome da live").font(tema::forte(14.0)));
        ui.add(
            egui::TextEdit::singleline(&mut e.titulo)
                .char_limit(100)
                .desired_width(f32::INFINITY),
        );
        ui.label(RichText::new("Descrição").font(tema::forte(14.0)));
        ui.add(
            egui::TextEdit::multiline(&mut e.descricao)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        {
            ui.add_space(6.0);
            let rotulo = if com_instagram {
                "Instagram (chave nova desta live)"
            } else {
                "Instagram (opcional: cole aqui para passar lá também)"
            };
            ui.label(RichText::new(rotulo).font(tema::forte(14.0)));
            abrir_ig |= campos_instagram(ui, p, &mut e.ig_url, &mut e.ig_chave);
        }
        if com_youtube {
            ui.add_space(6.0);
            seletor_privacidade(ui, p, &mut e.privacidade);
        }
        ui.add_space(10.0);
        let pode = !e.titulo.trim().is_empty();
        let mut salvou = false;
        ui.add_enabled_ui(pode, |ui| {
            if botao_principal(ui, "Salvar", p.vermelho, 36.0).clicked() {
                self.salvar_live(id);
                salvou = true;
            }
        });
        if abrir_ig {
            self.abrir_instagram(ui.ctx());
        }
        salvou
    }

    /// Editar um programa semanal. `true` = salvou.
    fn conteudo_editar_programa(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let p = self.p();
        explicacao(
            ui,
            p,
            "Vale para as próximas lives do programa. A live que já foi criada você muda nela mesma (Editar).",
        );
        ui.add_space(4.0);
        let com_youtube = travar(&self.ponte.dados)
            .recorrencias
            .iter()
            .any(|r| r.id == id && r.platforms.contains(&Platform::Youtube));
        let e = &mut self.edicao;
        ui.label(RichText::new("Nome padrão").font(tema::forte(14.0)));
        ui.add(
            egui::TextEdit::singleline(&mut e.titulo)
                .char_limit(100)
                .desired_width(f32::INFINITY),
        );
        ui.label(RichText::new("Descrição padrão").font(tema::forte(14.0)));
        ui.add(
            egui::TextEdit::multiline(&mut e.descricao)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);
        seletor_dias(ui, &mut e.dias);
        ui.horizontal(|ui| {
            ui.label("Hora");
            ui.add(egui::TextEdit::singleline(&mut e.hora).desired_width(80.0));
        });
        ui.checkbox(&mut e.sozinha, "Entrar no ar sozinha no horário");
        if com_youtube {
            ui.add_space(6.0);
            seletor_privacidade(ui, p, &mut e.privacidade);
        }
        ui.add_space(10.0);
        let pode = !e.titulo.trim().is_empty() && e.dias.iter().any(|d| *d);
        let mut salvou = false;
        ui.add_enabled_ui(pode, |ui| {
            if botao_principal(ui, "Salvar", p.vermelho, 36.0).clicked() {
                self.salvar_programa(id);
                salvou = true;
            }
        });
        salvou
    }

    /// Formulário de nova live. Devolve `true` quando criou.
    fn conteudo_nova_live(&mut self, ui: &mut egui::Ui) -> bool {
        let p = self.p();
        let mut abrir_ig = false;
        let conectado = [
            self.conectada(Platform::Youtube),
            self.conectada(Platform::Facebook),
            self.conectada(Platform::Instagram),
        ];
        let f = &mut self.form;
        ui.label(RichText::new("Nome da live").font(tema::forte(14.0)));
        ui.add(
            egui::TextEdit::singleline(&mut f.titulo)
                .hint_text("Ex.: Jornal da Manhã")
                .char_limit(100)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        ui.label(RichText::new("Descrição (opcional)").font(tema::forte(14.0)));
        ui.add(
            egui::TextEdit::multiline(&mut f.descricao)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(8.0);
        ui.label(RichText::new("Quando?").font(tema::forte(14.0)));
        ui.radio_value(
            &mut f.quando,
            Quando::Agora,
            "Agora: eu aperto Entrar no ar quando quiser",
        );
        ui.radio_value(&mut f.quando, Quando::Agendar, "Marcar dia e hora");
        if f.quando == Quando::Agendar {
            ui.indent("agendar", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Dia");
                    ui.add(egui::TextEdit::singleline(&mut f.dia).desired_width(100.0));
                    if ui.small_button("Hoje").clicked() {
                        f.dia = Local::now().format("%d/%m/%Y").to_string();
                    }
                    if ui.small_button("Amanhã").clicked() {
                        f.dia = (Local::now() + chrono::Duration::days(1))
                            .format("%d/%m/%Y")
                            .to_string();
                    }
                    ui.add_space(10.0);
                    ui.label("Hora");
                    ui.add(egui::TextEdit::singleline(&mut f.hora).desired_width(80.0));
                });
                ui.checkbox(&mut f.sozinha, "Entrar no ar sozinha nesse horário");
            });
        }
        ui.radio_value(
            &mut f.quando,
            Quando::Semanal,
            "Toda semana (ex.: seg a sex às 12:00)",
        );
        if f.quando == Quando::Semanal {
            ui.indent("semanal", |ui| {
                seletor_dias(ui, &mut f.dias);
                ui.horizontal(|ui| {
                    ui.label("Hora");
                    ui.add(egui::TextEdit::singleline(&mut f.hora).desired_width(80.0));
                });
                ui.checkbox(&mut f.sozinha, "Entrar no ar sozinha no horário");
                explicacao(
                    ui,
                    p,
                    "O app cria cada live um dia antes, com este nome e descrição. \
                     Aí é só mudar o título e a descrição daquele dia, se quiser.",
                );
            });
        }
        let semanal = f.quando == Quando::Semanal;
        if semanal {
            f.instagram = false;
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Onde vai passar?").font(tema::forte(14.0)));
        for (marcado, rede, ok) in [
            (&mut f.youtube, "YouTube", conectado[0]),
            (&mut f.facebook, "Facebook", conectado[1]),
            (&mut f.instagram, "Instagram", conectado[2]),
        ] {
            ui.horizontal(|ui| {
                if semanal && rede == "Instagram" {
                    ui.add_enabled(false, egui::Checkbox::new(marcado, rede));
                    ui.label(
                        RichText::new("(a chave muda a cada live: cole em Editar, no dia)")
                            .color(p.texto_mais_fraco)
                            .size(12.5),
                    );
                    return;
                }
                ui.checkbox(marcado, rede);
                if !ok {
                    ui.label(
                        RichText::new("(ainda não conectado: veja Contas)")
                            .color(p.ambar)
                            .size(12.5),
                    );
                }
            });
        }
        if f.instagram {
            ui.indent("ig", |ui| {
                abrir_ig = campos_instagram(ui, p, &mut f.ig_url, &mut f.ig_chave);
            });
        }
        if f.youtube {
            ui.add_space(8.0);
            seletor_privacidade(ui, p, &mut f.privacidade);
        }
        ui.add_space(12.0);
        let pode = !f.titulo.trim().is_empty()
            && (f.youtube || f.facebook || f.instagram)
            && (!semanal || f.dias.iter().any(|d| *d));
        let rotulo = if semanal {
            "Criar programa semanal"
        } else {
            "Criar live"
        };
        let mut criou = false;
        ui.add_enabled_ui(pode, |ui| {
            if botao_principal(ui, rotulo, p.vermelho, 38.0).clicked() {
                criou = self.criar_live();
            }
        });
        if abrir_ig {
            self.abrir_instagram(ui.ctx());
        }
        if !pode {
            ui.label(
                RichText::new("Dê um nome e escolha pelo menos uma rede.")
                    .color(p.texto_mais_fraco)
                    .size(12.5),
            );
        }
        criou
    }

    fn conteudo_contas(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let (contas, ig) = {
            let d = travar(&self.ponte.dados);
            if !self.form_ig.carregado && d.carregado {
                if let Some(c) = &d.instagram {
                    self.form_ig.usuario = c.username.clone();
                    self.form_ig.tipo = c.account_type.clone();
                    self.form_ig.live = c.live_enabled;
                }
                self.form_ig.carregado = true;
            }
            (d.contas.clone(), d.instagram.clone())
        };
        explicacao(
            ui,
            p,
            "Conecte uma vez: o login fica salvo e é renovado sozinho.",
        );
        ui.add_space(6.0);
        for c in &contas {
            cartao(ui, p, |ui| self.linha_conta(ui, c));
            ui.add_space(8.0);
        }
        cartao(ui, p, |ui| self.linha_instagram(ui, ig.as_ref()));
    }

    fn linha_conta(&mut self, ui: &mut egui::Ui, c: &StatusConta) {
        let p = self.p();
        let plat = c.platform;
        let (txt, cor) = if !c.configurado {
            ("falta configurar (Ajustes)", p.texto_mais_fraco)
        } else if c.precisa_reconectar {
            ("precisa conectar de novo", p.ambar)
        } else if c.conectado {
            ("conectado", p.verde)
        } else {
            ("não conectado", p.ambar)
        };
        ui.horizontal(|ui| {
            bolinha(ui, cor, 6.0);
            ui.label(RichText::new(plat.nome()).font(tema::titulo(17.0)));
            ui.label(RichText::new(txt).color(cor));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !c.configurado {
                    if ui.button("Abrir Ajustes").clicked() {
                        self.dialogo = Some(Dialogo::Ajustes);
                    }
                    return;
                }
                if c.conectado && ui.button("Desconectar").clicked() {
                    let s = self.ponte.state.clone();
                    self.ponte.acao(async move {
                        s.auth.desconectar(plat).await.map_err(erro)?;
                        Ok(format!("{plat} desconectado."))
                    });
                }
                let rot = if c.conectado {
                    "Conectar de novo"
                } else {
                    "Conectar"
                };
                if ui.button(rot).clicked() {
                    let s = self.ponte.state.clone();
                    let dados = self.ponte.dados.clone();
                    self.ponte.acao(async move {
                        let url = s.auth.iniciar_oauth(plat).await.map_err(erro)?;
                        travar(&dados).abrir_url = Some(url);
                        Ok(format!("{plat}: termine o login no navegador que abriu."))
                    });
                }
            });
        });
        if let Some(conta) = &c.conta {
            ui.label(RichText::new(format!("Conta: {conta}")).color(p.texto_fraco));
        }
        if let Some(e) = &c.last_error {
            ui.label(RichText::new(e).color(p.vermelho).size(12.5));
        }
        if plat == Platform::Facebook && c.configurado {
            egui::CollapsingHeader::new("Conectar colando um token (avançado)")
                .id_salt("fb-token")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.token_facebook)
                                .password(true)
                                .hint_text("token de usuário do Graph API Explorer")
                                .desired_width(300.0),
                        );
                        if ui
                            .add_enabled(
                                !self.token_facebook.trim().is_empty(),
                                egui::Button::new("Conectar"),
                            )
                            .clicked()
                        {
                            let s = self.ponte.state.clone();
                            let t = std::mem::take(&mut self.token_facebook);
                            self.ponte.acao(async move {
                                s.auth
                                    .conectar_facebook_com_token(t.trim())
                                    .await
                                    .map_err(erro)?;
                                Ok("Facebook conectado.".into())
                            });
                        }
                    });
                });
        }
    }

    fn linha_instagram(&mut self, ui: &mut egui::Ui, ig: Option<&InstagramAccount>) {
        let p = self.p();
        let ok = crate::platforms::instagram::validar_conta(ig).is_ok();
        ui.horizontal(|ui| {
            bolinha(ui, if ok { p.verde } else { p.texto_mais_fraco }, 6.0);
            ui.label(RichText::new("Instagram").font(tema::titulo(17.0)));
            ui.label(
                RichText::new(if ok { "pronto para usar" } else { "opcional" }).color(if ok {
                    p.verde
                } else {
                    p.texto_fraco
                }),
            );
        });
        explicacao(
            ui,
            p,
            "Só funciona com conta profissional (Criador de Conteúdo ou Comercial) com a Live \
             liberada. A cada live você copia a URL e a chave do próprio Instagram.",
        );
        if ui
            .button("Entrar no Instagram (janela do app)")
            .on_hover_text(
                "Abre o Chrome/Edge numa janela só do Sintonia Social. \
                 Entre uma vez: o login fica salvo nela.",
            )
            .clicked()
        {
            let ctx = ui.ctx().clone();
            self.abrir_instagram(&ctx);
        }
        let f = &mut self.form_ig;
        ui.horizontal(|ui| {
            ui.label("@");
            ui.add(
                egui::TextEdit::singleline(&mut f.usuario)
                    .hint_text("conta")
                    .desired_width(180.0),
            );
            egui::ComboBox::from_id_salt("tipo-ig")
                .selected_text(nome_tipo(&f.tipo))
                .show_ui(ui, |ui| {
                    for t in TIPOS_CONTA {
                        ui.selectable_value(&mut f.tipo, t.to_string(), nome_tipo(t));
                    }
                });
        });
        ui.checkbox(&mut f.live, "A conta tem a transmissão ao vivo liberada");
        if ui.button("Salvar Instagram").clicked() {
            let usuario = f.usuario.trim().trim_start_matches('@').to_string();
            let (tipo, live) = (f.tipo.clone(), f.live);
            let s = self.ponte.state.clone();
            self.ponte.acao(async move {
                if usuario.is_empty() || usuario.len() > 30 {
                    return Err("Informe o @ da conta do Instagram.".into());
                }
                repo::salvar_instagram(&s.db, &usuario, &tipo, live)
                    .await
                    .map_err(erro)?;
                Ok(if live {
                    "Instagram salvo.".into()
                } else {
                    format!("Instagram salvo, mas bloqueado: {MSG_PRE_REQUISITO}")
                })
            });
        }
    }

    fn conteudo_encoder(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let url = format!("{}/api/encoder/active-targets", self.base_local());
        let chave = self.ponte.state.cfg.encoder_api_key.clone();
        explicacao(
            ui,
            p,
            "Configure uma vez no software de transmissão (estilo vMix). Ele busca sozinho \
             o endereço e a chave de cada rede.",
        );
        ui.add_space(6.0);
        egui::Grid::new("enc")
            .num_columns(3)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Endereço").font(tema::forte(14.0)));
                ui.label(RichText::new(&url).monospace());
                if ui.small_button("Copiar").clicked() {
                    ui.ctx().copy_text(url.clone());
                    self.avisar("Endereço copiado.", true);
                }
                ui.end_row();
                ui.label(RichText::new("Chave (X-API-Key)").font(tema::forte(14.0)));
                let mostrada = if self.mostrar_chave_encoder {
                    chave.clone()
                } else {
                    mascarar(&chave)
                };
                ui.label(RichText::new(mostrada).monospace());
                ui.horizontal(|ui| {
                    if ui.small_button("Copiar").clicked() {
                        ui.ctx().copy_text(chave.clone());
                        self.avisar("Chave copiada.", true);
                    }
                    let r = if self.mostrar_chave_encoder {
                        "Esconder"
                    } else {
                        "Mostrar"
                    };
                    if ui.small_button(r).clicked() {
                        self.mostrar_chave_encoder = !self.mostrar_chave_encoder;
                    }
                });
                ui.end_row();
            });
        ui.add_space(10.0);
        egui::CollapsingHeader::new("Copiar URL e chave de cada rede (manual)")
            .id_salt("manual")
            .show(ui, |ui| {
                explicacao(ui, p, "Só se o software não buscar sozinho.");
                let (lives, _) = self.lives();
                for l in lives.iter().filter(|l| l.status != LiveStatus::Ended) {
                    ui.label(RichText::new(&l.title).font(tema::forte(14.0)));
                    for t in &l.targets {
                        let (Some(u), Some(k)) = (&t.rtmp_url, &t.stream_key) else {
                            continue;
                        };
                        ui.horizontal(|ui| {
                            ui.label(format!("{}:", t.platform.nome()));
                            if ui.small_button("Copiar URL").clicked() {
                                ui.ctx().copy_text(u.clone());
                                self.avisar("URL copiada.", true);
                            }
                            if ui.small_button("Copiar chave").clicked() {
                                ui.ctx().copy_text(k.clone());
                                self.avisar("Chave copiada.", true);
                            }
                        });
                    }
                    ui.add_space(4.0);
                }
            });
    }

    fn conteudo_ajustes(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let cfg = self.ponte.state.cfg.clone();
        explicacao(
            ui,
            p,
            "Credenciais dos apps do Google e da Meta. Depois de salvar, feche e abra o app.",
        );
        ui.add_space(6.0);
        egui::Grid::new("config")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                for (i, (_, rotulo, secreto)) in CAMPOS_CONFIG.iter().enumerate() {
                    ui.label(*rotulo);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.config[i])
                            .password(*secreto)
                            .desired_width(300.0),
                    );
                    if r.changed() {
                        self.config_alterada = true;
                    }
                    ui.end_row();
                }
            });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.config_alterada, egui::Button::new("Salvar"))
                .clicked()
            {
                let pares: Vec<(&str, &str)> = CAMPOS_CONFIG
                    .iter()
                    .zip(&self.config)
                    .map(|((k, _, _), v)| (*k, v.as_str()))
                    .collect();
                match config_local::gravar_chaves(&self.pastas.arquivo_env(), &pares) {
                    Ok(()) => self.avisar("Salvo. Feche e abra o app para usar.", true),
                    Err(e) => self.avisar(format!("Não consegui salvar: {e}"), false),
                }
                self.config_alterada = false;
            }
            if self.config_alterada {
                ui.colored_label(p.ambar, "Não salvo");
            }
        });
        ui.add_space(8.0);
        egui::CollapsingHeader::new(
            "Endereços de retorno do login (cadastrar no Google e na Meta)",
        )
        .id_salt("redirects")
        .show(ui, |ui| {
            for plat in ["youtube", "facebook"] {
                let u = cfg.redirect_uri(plat);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&u).monospace().size(12.5));
                    if ui.small_button("Copiar").clicked() {
                        ui.ctx().copy_text(u.clone());
                    }
                });
            }
        });
        egui::CollapsingHeader::new("Arquivos e painel web")
            .id_salt("arquivos")
            .show(ui, |ui| {
                for (rotulo, caminho) in [
                    (
                        "Configuração",
                        self.pastas.arquivo_env().display().to_string(),
                    ),
                    ("Banco de dados", cfg.database_url.clone()),
                    ("Log", self.pastas.log().display().to_string()),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(format!("{rotulo}:"));
                        ui.label(RichText::new(&caminho).monospace().size(12.0));
                        if ui.small_button("Copiar").clicked() {
                            ui.ctx().copy_text(caminho.clone());
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button("Abrir painel web").clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(format!("{}/", self.base_local())));
                    }
                    if ui.small_button("Copiar senha do painel").clicked() {
                        ui.ctx().copy_text(cfg.admin_token.clone());
                    }
                });
            });
    }
}

// ---------------------------------------------------------------------------
// Erro antes de abrir (configuração ou banco)
// ---------------------------------------------------------------------------

struct ErroFatal(String);

impl eframe::App for ErroFatal {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let p = tema::ESCURO;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.fundo).inner_margin(Margin::same(20)))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("O Sintonia Social não conseguiu abrir")
                        .size(18.0)
                        .strong()
                        .color(p.vermelho),
                );
                ui.add_space(8.0);
                ui.label(RichText::new(&self.0).color(p.texto));
                ui.add_space(8.0);
                if ui.button("Copiar mensagem").clicked() {
                    ui.ctx().copy_text(self.0.clone());
                }
            });
    }
}

pub fn mostrar_erro_fatal(opcoes: eframe::NativeOptions, msg: String) -> anyhow::Result<()> {
    eframe::run_native(
        "Sintonia Social",
        opcoes,
        Box::new(move |cc| {
            tema::aplicar(&cc.egui_ctx, true);
            Ok(Box::new(ErroFatal(msg)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("falha na janela: {e}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn separa_url_e_chave_do_instagram() {
        let url = "rtmps://edgetee-upload-gru1-1.xx.fbcdn.net:443/rtmp/";
        let chave = "17912345678901234?s_bl=1&s_psm=1&s_sw=0&s_vt=ig&a=AbCd";
        let esperado = Some((url.to_string(), chave.to_string()));
        assert_eq!(separar_instagram(&format!("{url}\n{chave}")), esperado);
        assert_eq!(separar_instagram(&format!("  {url}  {chave} ")), esperado);
        assert_eq!(separar_instagram(&format!("{url}{chave}")), esperado);
        assert_eq!(separar_instagram(&format!("{chave}\n{url}")), esperado);
        // Só a URL, ou só a chave: não há o que separar.
        assert_eq!(separar_instagram(url), None);
        assert_eq!(separar_instagram(chave), None);
        assert_eq!(separar_instagram(""), None);
    }

    #[test]
    fn horario_vazio_e_invalido() {
        assert_eq!(ler_horario("  ").unwrap(), None);
        assert!(ler_horario("31/02/2026 10:00").is_err());
        assert!(ler_horario("amanhã").is_err());
    }

    #[test]
    fn horario_ida_e_volta() {
        let h = ler_horario("15/03/2027 20:30").unwrap().unwrap();
        assert_eq!(data_local(h), "15/03/2027 20:30");
    }
}
