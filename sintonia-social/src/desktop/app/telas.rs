//! Tela passo a passo: 1 conectar contas, 2 criar a live, 3 entrar no ar.

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke};

use super::*;

impl SocialApp {
    pub(super) fn tela_passos(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let contas_ok = self.conectada(Platform::Youtube) || self.conectada(Platform::Facebook);
        let (lives, _) = self.lives();
        let programas = travar(&self.ponte.dados).recorrencias.clone();
        let tem_live = lives.iter().any(|l| l.status != LiveStatus::Ended) || !programas.is_empty();
        let no_ar = lives.iter().any(|l| l.status == LiveStatus::Live);

        egui::Panel::left("passos")
            .exact_size(250.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(p.painel)
                    .stroke(Stroke::new(1.0, p.borda))
                    .inner_margin(Margin::same(16)),
            )
            .show(ui, |ui| {
                self.marca(ui, 40.0);
                ui.add_space(22.0);
                for (n, nome, feito) in [
                    (1u8, "Conectar contas", contas_ok),
                    (2, "Criar a live", tem_live),
                    (3, "Entrar no ar", no_ar),
                ] {
                    self.item_passo(ui, n, nome, feito);
                    ui.add_space(6.0);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let rotulo = if self.escuro {
                        "Tema claro"
                    } else {
                        "Tema escuro"
                    };
                    if ui.small_button(rotulo).clicked() {
                        self.escuro = !self.escuro;
                        tema::aplicar(ui.ctx(), self.escuro);
                        self.salvar_pref("APP_TEMA", if self.escuro { "escuro" } else { "claro" });
                    }
                    ui.add_space(6.0);
                    if ui.button("Ajustes").clicked() {
                        self.dialogo = Some(Dialogo::Ajustes);
                    }
                    if ui.button("Dados para o encoder").clicked() {
                        self.dialogo = Some(Dialogo::Encoder);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.fundo).inner_margin(Margin::symmetric(28, 22)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(800.0);
                        let (titulo, ajuda) = match self.passo {
                            1 => ("Conectar contas", "Conecte as redes onde as lives vão passar."),
                            2 => (
                                "Criar a live",
                                "Dê um nome, escolha quando (uma vez ou toda semana) e onde vai passar.",
                            ),
                            _ => (
                                "Entrar no ar",
                                "Ligue o encoder e aperte Entrar no ar, ou deixe a live entrar sozinha no horário.",
                            ),
                        };
                        ui.label(
                            RichText::new(format!("Passo {} de 3", self.passo))
                                .color(p.texto_mais_fraco),
                        );
                        ui.label(RichText::new(titulo).font(tema::titulo(26.0)));
                        explicacao(ui, p, ajuda);
                        ui.add_space(14.0);
                        match self.passo {
                            1 => self.conteudo_contas(ui),
                            2 => {
                                let criou = cartao(ui, p, |ui| self.conteudo_nova_live(ui));
                                if criou {
                                    self.passo = 3;
                                }
                            }
                            _ => self.passo_no_ar(ui, &lives, &programas),
                        }
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            if self.passo > 1 && ui.button("Voltar").clicked() {
                                self.passo -= 1;
                            }
                            if self.passo < 3
                                && botao_principal(ui, "Próximo passo", p.vermelho, 34.0).clicked()
                            {
                                self.passo += 1;
                            }
                        });
                    });
            });
    }

    fn item_passo(&mut self, ui: &mut egui::Ui, n: u8, nome: &str, feito: bool) {
        let p = self.p();
        let atual = self.passo == n;
        let fundo = if atual {
            p.painel2
        } else {
            Color32::TRANSPARENT
        };
        let r = Frame::new()
            .fill(fundo)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                    let cor = if feito {
                        p.verde
                    } else if atual {
                        p.vermelho
                    } else {
                        p.borda
                    };
                    ui.painter().circle_filled(r.center(), 14.0, cor);
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        if feito {
                            "ok".to_string()
                        } else {
                            n.to_string()
                        },
                        tema::forte(if feito { 11.0 } else { 14.0 }),
                        Color32::WHITE,
                    );
                    ui.label(RichText::new(nome).font(if atual {
                        tema::forte(15.5)
                    } else {
                        egui::FontId::proportional(15.5)
                    }));
                });
            })
            .response
            .interact(egui::Sense::click());
        if r.clicked() {
            self.passo = n;
        }
    }

    // ------------------------------------------------------------- Passo 3

    fn passo_no_ar(
        &mut self,
        ui: &mut egui::Ui,
        lives: &[LiveView],
        programas: &[RecorrenciaView],
    ) {
        let p = self.p();
        let ativas: Vec<&LiveView> = lives
            .iter()
            .filter(|l| l.status != LiveStatus::Ended)
            .collect();
        let encerradas: Vec<&LiveView> = lives
            .iter()
            .filter(|l| l.status == LiveStatus::Ended)
            .collect();
        if ativas.is_empty() {
            ui.label(RichText::new("Nenhuma live marcada").font(tema::titulo(18.0)));
            explicacao(ui, p, "Volte ao passo 2 para criar uma.");
            ui.add_space(10.0);
        }
        for l in ativas {
            self.cartao_live(ui, l);
        }

        if !programas.is_empty() {
            ui.add_space(12.0);
            titulo_secao(ui, "Toda semana");
            for r in programas {
                self.cartao_programa(ui, r);
            }
        }

        if !encerradas.is_empty() {
            ui.add_space(12.0);
            egui::CollapsingHeader::new(format!("Encerradas ({})", encerradas.len()))
                .id_salt("encerradas")
                .show(ui, |ui| {
                    explicacao(
                        ui,
                        p,
                        "Usar de novo copia o nome, a descrição e as redes para uma live nova.",
                    );
                    for l in encerradas.iter().take(30) {
                        ui.horizontal(|ui| {
                            bolinha(ui, p.texto_mais_fraco, 4.0);
                            ui.label(&l.title);
                            ui.label(RichText::new(frase_horario(l)).color(p.texto_mais_fraco));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Usar de novo").clicked() {
                                        self.usar_de_novo(l);
                                    }
                                },
                            );
                        });
                    }
                });
        }
    }

    fn cartao_live(&mut self, ui: &mut egui::Ui, l: &LiveView) {
        let p = self.p();
        let no_ar = matches!(l.status, LiveStatus::Live | LiveStatus::Starting);
        let borda = if no_ar { p.vermelho } else { p.borda };
        let instagram_manual = l
            .targets
            .iter()
            .any(|t| t.platform == Platform::Instagram && t.status == TargetStatus::Manual);
        Frame::new()
            .fill(p.painel)
            .stroke(Stroke::new(if no_ar { 2.0 } else { 1.0 }, borda))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let (t, c, cheia) = situacao_live(l, p);
                            etiqueta(ui, t, c, cheia);
                            if l.recorrencia_id.is_some() {
                                etiqueta(ui, "toda semana", p.texto_fraco, false);
                            }
                            if no_ar && let Some(c) = cronometro(l) {
                                ui.label(RichText::new(c).monospace().color(p.vermelho));
                            }
                        });
                        ui.label(RichText::new(&l.title).font(tema::titulo(19.0)));
                        ui.label(RichText::new(frase_horario(l)).color(p.texto_fraco));
                        self.redes_da_live(ui, l, no_ar || l.status == LiveStatus::Error);
                        if let Some(e) = &l.last_error {
                            ui.label(RichText::new(e).color(p.vermelho).size(12.5));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.botoes_live(ui, l);
                    });
                });
                if instagram_manual {
                    ui.add_space(8.0);
                    Frame::new()
                        .fill(p.ambar.gamma_multiply(0.14))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("Falta 1 clique no Instagram")
                                    .font(tema::forte(14.0))
                                    .color(p.ambar),
                            );
                            ui.label(
                                "Com o encoder transmitindo, abra o Instagram no navegador e aperte \
                                 \"Transmitir ao vivo\". O Instagram não deixa nenhum programa de fora \
                                 apertar esse botão: só o YouTube e o Facebook entram sozinhos.",
                            );
                            if ui.button("Abrir o Instagram").clicked() {
                                ui.ctx()
                                    .open_url(egui::OpenUrl::new_tab("https://www.instagram.com/"));
                            }
                        });
                }
            });
        ui.add_space(8.0);
    }

    fn botoes_live(&mut self, ui: &mut egui::Ui, l: &LiveView) {
        let p = self.p();
        match l.status {
            LiveStatus::Live | LiveStatus::Starting => {
                let encerrar = egui::Button::new(
                    RichText::new("Encerrar")
                        .font(tema::forte(15.0))
                        .color(p.texto),
                )
                .fill(p.painel2)
                .stroke(Stroke::new(1.5, p.texto_fraco))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(128.0, 40.0));
                if ui.add(encerrar).clicked() {
                    self.dialogo = Some(Dialogo::Encerrar {
                        id: l.id.clone(),
                        titulo: l.title.clone(),
                    });
                }
            }
            LiveStatus::Scheduled | LiveStatus::Ready => {
                if botao_principal(ui, "Entrar no ar", p.vermelho, 40.0).clicked() {
                    self.entrar_no_ar(&l.id);
                }
                if ui.button("Editar").clicked() {
                    self.abrir_edicao_live(l);
                }
            }
            LiveStatus::Error => {
                if botao_principal(ui, "Tentar de novo", p.ambar, 40.0).clicked() {
                    self.tentar_de_novo(&l.id);
                }
                if ui.button("Editar").clicked() {
                    self.abrir_edicao_live(l);
                }
            }
            LiveStatus::Ended => {}
        }
    }

    fn cartao_programa(&mut self, ui: &mut egui::Ui, r: &RecorrenciaView) {
        let p = self.p();
        Frame::new()
            .fill(p.painel)
            .stroke(Stroke::new(1.0, p.borda))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if r.ativo {
                                etiqueta(ui, "Ativo", p.verde, false);
                            } else {
                                etiqueta(ui, "Pausado", p.texto_mais_fraco, false);
                            }
                            ui.label(RichText::new(&r.title).font(tema::forte(16.0)));
                        });
                        let redes: Vec<&str> = r.platforms.iter().map(|p| p.nome()).collect();
                        let mut linha = format!(
                            "{} · {}",
                            recorrencia::descrever(&r.dias, &r.hora),
                            redes.join(" e ")
                        );
                        if r.auto_publish {
                            linha.push_str(" · entra sozinha");
                        }
                        ui.label(RichText::new(linha).color(p.texto_fraco));
                        if let Some(q) = r.proxima {
                            ui.label(
                                RichText::new(format!("próxima: {}", quando_texto(q)))
                                    .color(p.texto_mais_fraco)
                                    .size(12.5),
                            );
                        }
                        if let Some(e) = &r.last_error {
                            ui.label(RichText::new(e).color(p.vermelho).size(12.5));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Apagar").clicked() {
                            self.dialogo = Some(Dialogo::ApagarPrograma {
                                id: r.id.clone(),
                                titulo: r.title.clone(),
                            });
                        }
                        let (rot, ativo, msg) = if r.ativo {
                            ("Pausar", false, "Programa pausado.")
                        } else {
                            ("Retomar", true, "Programa retomado.")
                        };
                        if ui.button(rot).clicked() {
                            self.alterar_programa(
                                &r.id,
                                AlteracaoRecorrencia {
                                    ativo: Some(ativo),
                                    ..Default::default()
                                },
                                msg,
                            );
                        }
                        if ui.button("Editar").clicked() {
                            self.abrir_edicao_programa(r);
                        }
                    });
                });
            });
        ui.add_space(8.0);
    }
}
