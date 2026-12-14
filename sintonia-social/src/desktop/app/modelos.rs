//! Os três modelos de tela (em avaliação). Todos usam as mesmas ações e as
//! mesmas janelinhas (Nova live, Contas, Encoder, Ajustes).

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke};

use super::*;

impl SocialApp {
    fn barra_marca(&mut self, ui: &mut egui::Ui, centro: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let p = self.p();
        egui::Panel::top("marca")
            .frame(
                Frame::new()
                    .fill(p.painel)
                    .stroke(Stroke::new(1.0, p.borda))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    self.marca(ui, 40.0);
                    ui.add_space(24.0);
                    centro(self, ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.botoes_canto(ui);
                    });
                });
            });
    }

    /// Aviso amarelo quando nenhuma rede está conectada.
    fn aviso_contas(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        if self.conectada(Platform::Youtube) || self.conectada(Platform::Facebook) {
            return;
        }
        Frame::new()
            .fill(p.ambar.gamma_multiply(0.15))
            .stroke(Stroke::new(1.0, p.ambar))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Primeiro passo: conecte o YouTube e o Facebook.")
                            .color(p.texto),
                    );
                    if ui.button("Conectar contas").clicked() {
                        self.dialogo = Some(Dialogo::Contas);
                    }
                });
            });
        ui.add_space(10.0);
    }

    /// Botões de uma live (os mesmos nos três modelos).
    fn botoes_live(&mut self, ui: &mut egui::Ui, l: &LiveView, altura: f32) {
        let p = self.p();
        match l.status {
            LiveStatus::Live | LiveStatus::Starting => {
                if botao_principal(ui, "Encerrar", p.painel2, altura)
                    .on_hover_text("Tira a live do ar")
                    .clicked()
                {
                    self.dialogo = Some(Dialogo::Encerrar {
                        id: l.id.clone(),
                        titulo: l.title.clone(),
                    });
                }
            }
            LiveStatus::Scheduled | LiveStatus::Ready => {
                if botao_principal(ui, "Entrar no ar", p.vermelho, altura).clicked() {
                    self.entrar_no_ar(&l.id);
                }
            }
            LiveStatus::Error => {
                if botao_principal(ui, "Tentar de novo", p.ambar, altura).clicked() {
                    self.tentar_de_novo(&l.id);
                }
            }
            LiveStatus::Ended => {}
        }
    }

    fn vazio(&mut self, ui: &mut egui::Ui, carregado: bool) {
        let p = self.p();
        if !carregado {
            ui.spinner();
            return;
        }
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Nenhuma live ainda").font(tema::titulo(20.0)));
            explicacao(ui, p, "Clique em Nova live para criar a primeira.");
        });
    }

    // =======================================================================
    // Modelo 1 — Lista simples
    // =======================================================================

    pub(super) fn modelo_lista(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        self.barra_marca(ui, |_, _| {});
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.fundo)
                    .inner_margin(Margin::symmetric(24, 18)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(900.0);
                        self.aviso_contas(ui);
                        if botao_principal(ui, "+  Nova live", p.vermelho, 44.0).clicked() {
                            self.dialogo = Some(Dialogo::NovaLive);
                        }
                        ui.add_space(16.0);
                        let (lives, carregado) = self.lives();
                        let no_ar: Vec<&LiveView> = lives
                            .iter()
                            .filter(|l| matches!(l.status, LiveStatus::Live | LiveStatus::Starting))
                            .collect();
                        let proximas: Vec<&LiveView> = lives
                            .iter()
                            .filter(|l| {
                                matches!(
                                    l.status,
                                    LiveStatus::Scheduled | LiveStatus::Ready | LiveStatus::Error
                                )
                            })
                            .collect();
                        let encerradas: Vec<&LiveView> = lives
                            .iter()
                            .filter(|l| l.status == LiveStatus::Ended)
                            .collect();
                        if lives.is_empty() {
                            self.vazio(ui, carregado);
                        }
                        if !no_ar.is_empty() {
                            titulo_secao(ui, "No ar agora");
                            for l in no_ar {
                                self.linha_lista(ui, l, true);
                            }
                            ui.add_space(10.0);
                        }
                        if !proximas.is_empty() {
                            titulo_secao(ui, "Próximas");
                            for l in proximas {
                                self.linha_lista(ui, l, false);
                            }
                        }
                        if !encerradas.is_empty() {
                            ui.add_space(10.0);
                            egui::CollapsingHeader::new(format!(
                                "Encerradas ({})",
                                encerradas.len()
                            ))
                            .id_salt("encerradas")
                            .show(ui, |ui| {
                                for l in encerradas.iter().take(20) {
                                    ui.horizontal(|ui| {
                                        bolinha(ui, p.texto_mais_fraco, 4.0);
                                        ui.label(&l.title);
                                        ui.label(
                                            RichText::new(frase_horario(l))
                                                .color(p.texto_mais_fraco),
                                        );
                                    });
                                }
                            });
                        }
                    });
            });
    }

    fn linha_lista(&mut self, ui: &mut egui::Ui, l: &LiveView, no_ar: bool) {
        let p = self.p();
        let borda = if no_ar { p.vermelho } else { p.borda };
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
                        self.botoes_live(ui, l, 40.0);
                    });
                });
            });
        ui.add_space(8.0);
    }

    // =======================================================================
    // Modelo 2 — Passo a passo
    // =======================================================================

    pub(super) fn modelo_passos(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let contas_ok = self.conectada(Platform::Youtube) || self.conectada(Platform::Facebook);
        let (lives, carregado) = self.lives();
        let tem_live = lives.iter().any(|l| l.status != LiveStatus::Ended);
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
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(780.0);
                    let (titulo, ajuda) = match self.passo {
                        1 => (
                            "Conectar contas",
                            "Conecte as redes onde as lives vão passar.",
                        ),
                        2 => (
                            "Criar a live",
                            "Dê um nome, escolha quando e em quais redes vai passar.",
                        ),
                        _ => (
                            "Entrar no ar",
                            "Ligue o encoder e aperte Entrar no ar (ou deixe a live entrar sozinha no horário).",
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
                        _ => {
                            let ativas: Vec<&LiveView> =
                                lives.iter().filter(|l| l.status != LiveStatus::Ended).collect();
                            if ativas.is_empty() {
                                self.vazio(ui, carregado);
                            }
                            for l in ativas {
                                let no_ar = matches!(l.status, LiveStatus::Live | LiveStatus::Starting);
                                self.linha_lista(ui, l, no_ar);
                            }
                        }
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

    // =======================================================================
    // Modelo 3 — Estúdio
    // =======================================================================

    pub(super) fn modelo_estudio(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let (lives, carregado) = self.lives();
        let no_ar = lives.iter().find(|l| l.status == LiveStatus::Live).cloned();

        self.barra_marca(ui, |_, ui| {
            // Tally: o que está no ar, grande, no meio da barra.
            let (fundo, texto) = match &no_ar {
                Some(l) => (
                    p.vermelho,
                    format!(
                        "NO AR   {}   {}",
                        l.title,
                        cronometro(l).unwrap_or_default()
                    ),
                ),
                None => (p.painel2, "FORA DO AR".to_string()),
            };
            Frame::new()
                .fill(fundo)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(18, 8))
                .show(ui, |ui| {
                    let cor = if no_ar.is_some() {
                        Color32::WHITE
                    } else {
                        p.texto_fraco
                    };
                    ui.label(RichText::new(texto).font(tema::titulo(17.0)).color(cor));
                });
        });

        let ativas: Vec<LiveView> = lives
            .iter()
            .filter(|l| l.status != LiveStatus::Ended)
            .cloned()
            .collect();
        if self
            .selecionada
            .as_ref()
            .is_none_or(|id| !ativas.iter().any(|l| &l.id == id))
        {
            self.selecionada = ativas.first().map(|l| l.id.clone());
        }

        egui::Panel::left("lista")
            .exact_size(300.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(p.painel)
                    .stroke(Stroke::new(1.0, p.borda))
                    .inner_margin(Margin::same(14)),
            )
            .show(ui, |ui| {
                ui.scope(|ui| {
                    ui.set_width(ui.available_width());
                    if botao_principal(ui, "+  Nova live", p.vermelho, 40.0).clicked() {
                        self.dialogo = Some(Dialogo::NovaLive);
                    }
                });
                ui.add_space(10.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for l in &ativas {
                        let sel = self.selecionada.as_deref() == Some(l.id.as_str());
                        let (t, c, _) = situacao_live(l, p);
                        let r = Frame::new()
                            .fill(if sel { p.painel2 } else { Color32::TRANSPARENT })
                            .stroke(Stroke::new(
                                1.0,
                                if sel { p.borda } else { Color32::TRANSPARENT },
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    bolinha(ui, c, 5.0);
                                    ui.label(RichText::new(t).color(c).size(12.5));
                                });
                                ui.label(RichText::new(&l.title).font(tema::forte(15.0)));
                                let quando = l
                                    .scheduled_at
                                    .map(quando_texto)
                                    .unwrap_or_else(|| "sem horário".into());
                                ui.label(
                                    RichText::new(quando).color(p.texto_mais_fraco).size(12.5),
                                );
                            })
                            .response
                            .interact(egui::Sense::click());
                        if r.clicked() {
                            self.selecionada = Some(l.id.clone());
                        }
                        ui.add_space(4.0);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.fundo)
                    .inner_margin(Margin::symmetric(32, 24)),
            )
            .show(ui, |ui| {
                self.aviso_contas(ui);
                let Some(l) = ativas
                    .iter()
                    .find(|l| Some(l.id.as_str()) == self.selecionada.as_deref())
                    .cloned()
                else {
                    self.vazio(ui, carregado);
                    return;
                };
                let (t, c, cheia) = situacao_live(&l, p);
                etiqueta(ui, t, c, cheia);
                ui.add_space(4.0);
                ui.label(RichText::new(&l.title).font(tema::titulo(30.0)));
                ui.label(
                    RichText::new(frase_horario(&l))
                        .color(p.texto_fraco)
                        .size(15.0),
                );
                if !l.description.is_empty() {
                    ui.label(RichText::new(&l.description).color(p.texto_mais_fraco));
                }
                if let Some(e) = &l.last_error {
                    ui.label(RichText::new(e).color(p.vermelho));
                }
                ui.add_space(18.0);
                ui.scope(|ui| {
                    ui.set_width(320.0);
                    self.botoes_live(ui, &l, 56.0);
                });
                ui.add_space(22.0);
                ui.horizontal_wrapped(|ui| {
                    for t in &l.targets {
                        let (txt, cor) = situacao_destino(t.status, p);
                        Frame::new()
                            .fill(p.painel)
                            .stroke(Stroke::new(1.0, p.borda))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_width(200.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        bolinha(ui, cor, 7.0);
                                        ui.label(
                                            RichText::new(t.platform.nome())
                                                .font(tema::titulo(17.0)),
                                        );
                                    });
                                    ui.label(RichText::new(txt).color(cor));
                                });
                            });
                    }
                });
            });
    }
}
