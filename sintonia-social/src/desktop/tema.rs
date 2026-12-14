//! Tema do app desktop: só os elementos do Sintonia (ícone, vermelho de
//! destaque e a convenção de tally — vermelho no ar, verde pronto, âmbar
//! atenção). O resto é o visual padrão do egui, ajustado para escuro/claro.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Stroke,
    TextStyle, Visuals, epaint::text::VariationCoords,
};

/// Paleta (mesmos tons das variáveis CSS do Sintonia, temas escuro e claro).
#[derive(Debug, Clone, Copy)]
pub struct Paleta {
    pub fundo: Color32,
    pub painel: Color32,
    pub painel2: Color32,
    pub borda: Color32,
    pub texto: Color32,
    pub texto_fraco: Color32,
    pub texto_mais_fraco: Color32,
    pub vermelho: Color32,
    pub ambar: Color32,
    pub verde: Color32,
    pub azul: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const ESCURO: Paleta = Paleta {
    fundo: hex(0x14161A),
    painel: hex(0x1B1E24),
    painel2: hex(0x21252C),
    borda: hex(0x2A2E37),
    texto: hex(0xF0F1F3),
    texto_fraco: hex(0x9096A1),
    texto_mais_fraco: hex(0x5D636F),
    vermelho: hex(0xE4372B),
    ambar: hex(0xE8A93A),
    verde: hex(0x4CAF6D),
    azul: hex(0x4C8BE8),
};

pub const CLARO: Paleta = Paleta {
    fundo: hex(0xF4F5F7),
    painel: hex(0xFFFFFF),
    painel2: hex(0xECEEF1),
    borda: hex(0xC7CBD1),
    texto: hex(0x15171B),
    texto_fraco: hex(0x464B54),
    texto_mais_fraco: hex(0x6B7078),
    vermelho: hex(0xC22A1F),
    ambar: hex(0x96650E),
    verde: hex(0x1E7A45),
    azul: hex(0x1D5FC2),
};

pub fn paleta(escuro: bool) -> Paleta {
    if escuro { ESCURO } else { CLARO }
}

/// Fonte de títulos (Space Grotesk) — a da marca "Sintonia".
pub fn titulo(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("sintonia-titulo".into()))
}

/// Peso forte do IBM Plex Sans (botões principais, rótulos).
pub fn forte(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("sintonia-forte".into()))
}

const PLEX_SANS: &[u8] = include_bytes!("../../assets/fonts/IBMPlexSans-Variable.ttf");
const PLEX_MONO: &[u8] = include_bytes!("../../assets/fonts/IBMPlexMono-Medium.ttf");
const SPACE_GROTESK: &[u8] = include_bytes!("../../assets/fonts/SpaceGrotesk-Variable.ttf");

fn variavel(bytes: &'static [u8], peso: f32) -> FontData {
    FontData::from_static(bytes).tweak(FontTweak {
        coords: VariationCoords::new([(b"wght", peso)]),
        ..Default::default()
    })
}

/// Fontes do Sintonia (as mesmas do Teleprompter e do Stream); as padrão do
/// egui ficam de reserva para símbolos.
pub fn fontes() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut insere = |nome: &str, dados: FontData| {
        defs.font_data.insert(nome.to_string(), Arc::new(dados));
    };
    insere("IBM Plex Sans", variavel(PLEX_SANS, 400.0));
    insere("IBM Plex Sans SemiBold", variavel(PLEX_SANS, 600.0));
    insere("IBM Plex Mono", FontData::from_static(PLEX_MONO));
    insere("Space Grotesk", variavel(SPACE_GROTESK, 600.0));
    let reserva = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let com_reserva = |primeira: &str| {
        let mut v = vec![primeira.to_string()];
        v.extend(reserva.iter().cloned());
        v
    };
    defs.families
        .insert(FontFamily::Proportional, com_reserva("IBM Plex Sans"));
    defs.families.insert(
        FontFamily::Name("sintonia-forte".into()),
        com_reserva("IBM Plex Sans SemiBold"),
    );
    defs.families.insert(
        FontFamily::Name("sintonia-titulo".into()),
        com_reserva("Space Grotesk"),
    );
    if let Some(mono) = defs.families.get_mut(&FontFamily::Monospace) {
        mono.insert(0, "IBM Plex Mono".into());
    }
    defs
}

/// Aplica o tema no contexto do egui.
pub fn aplicar(ctx: &egui::Context, escuro: bool) {
    let p = paleta(escuro);
    let mut v = if escuro {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = p.fundo;
    v.window_fill = p.painel;
    v.window_stroke = Stroke::new(1.0, p.borda);
    v.extreme_bg_color = if escuro { hex(0x101216) } else { p.painel };
    v.faint_bg_color = p.painel2;
    v.hyperlink_color = p.azul;
    v.warn_fg_color = p.ambar;
    v.error_fg_color = p.vermelho;
    v.selection.bg_fill = p.vermelho.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, p.texto);
    v.window_corner_radius = CornerRadius::same(10);
    let raio = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.painel;
    w.noninteractive.weak_bg_fill = p.painel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.borda);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.texto);
    for (estado, fundo) in [
        (&mut w.inactive, p.painel2),
        (&mut w.hovered, p.borda),
        (&mut w.active, p.borda),
        (&mut w.open, p.painel2),
    ] {
        estado.bg_fill = fundo;
        estado.weak_bg_fill = fundo;
        estado.corner_radius = raio;
        estado.fg_stroke = Stroke::new(1.0, p.texto);
    }
    w.inactive.bg_stroke = Stroke::new(1.0, p.borda);
    w.hovered.bg_stroke = Stroke::new(1.0, p.texto_fraco);
    w.active.bg_stroke = Stroke::new(1.0, p.vermelho);
    ctx.set_theme(if escuro {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Heading, titulo(20.0));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.5));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(13.0));
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
    });
}
