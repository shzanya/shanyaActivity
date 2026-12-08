use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals, vec2};

pub const BG: Color32 = Color32::from_rgb(20, 16, 22);
pub const CARD: Color32 = Color32::from_rgb(30, 24, 33);
pub const CARD_RAISED: Color32 = Color32::from_rgb(41, 33, 45);
pub const BORDER: Color32 = Color32::from_rgb(54, 43, 58);
pub const HOVER: Color32 = Color32::from_rgb(52, 41, 56);
pub const SELECTED: Color32 = Color32::from_rgb(72, 56, 77);

pub const TEXT: Color32 = Color32::from_rgb(245, 232, 237);
pub const TEXT_DIM: Color32 = Color32::from_rgb(186, 170, 180);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(118, 112, 122);
pub const TEXT_ON_LIGHT: Color32 = Color32::from_rgb(43, 38, 48);

pub const ACCENT: Color32 = Color32::from_rgb(245, 154, 192);
pub const CRIMSON: Color32 = Color32::from_rgb(143, 45, 70);

pub const CPU: Color32 = ACCENT;
pub const GPU: Color32 = Color32::from_rgb(183, 156, 255);
pub const MEMORY: Color32 = Color32::from_rgb(242, 196, 109);
pub const DISK: Color32 = Color32::from_rgb(255, 122, 147);
pub const OK: Color32 = Color32::from_rgb(139, 224, 176);

pub const RADIUS: u8 = 16;
pub const GAP: f32 = 10.0;

const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn text_on(fill: Color32) -> Color32 {
    let [r, g, b, _] = fill.to_array();
    let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if luma > 150.0 { TEXT_ON_LIGHT } else { TEXT }
}

pub fn window_icon() -> egui::IconData {
    const SIZE: usize = 64;
    egui::IconData { rgba: crate::icon::render(SIZE), width: SIZE as u32, height: SIZE as u32 }
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_visuals(visuals());
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.slider_width = 170.0;
    });
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into())).join("Fonts");
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    let mut load = |name: &str, file: &str| -> Option<String> {
        let bytes = std::fs::read(dir.join(file)).ok()?;
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
        Some(name.to_owned())
    };
    let regular = load("segoe", "segoeui.ttf");
    let semibold = load("segoe-semibold", "seguisb.ttf");

    let family = |primary: Option<String>| primary.into_iter().chain(fallback.iter().cloned()).collect::<Vec<_>>();
    let semibold_family = family(semibold.or_else(|| regular.clone()));
    fonts.families.insert(FontFamily::Proportional, family(regular));
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), semibold_family);

    let icon_font = FontData::from_static(egui_phosphor::variants::bytes::fill::FONT)
        .tweak(egui::FontTweak { y_offset_factor: 0.08, ..Default::default() });
    fonts.font_data.insert(super::glyphs::FAMILY.to_owned(), Arc::new(icon_font));
    fonts.families.insert(FontFamily::Name(super::glyphs::FAMILY.into()), vec![super::glyphs::FAMILY.to_owned()]);
    fonts
}

fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = CRIMSON;
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    let radius = CornerRadius::same(8);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, CARD),
        (&mut v.widgets.inactive, CARD_RAISED),
        (&mut v.widgets.hovered, HOVER),
        (&mut v.widgets.active, SELECTED),
        (&mut v.widgets.open, CARD_RAISED),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.corner_radius = radius;
        w.bg_stroke = Stroke::new(1.0, BORDER);
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.6));
    v
}
