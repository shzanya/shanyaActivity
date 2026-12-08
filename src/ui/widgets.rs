use std::fmt::Debug;
use std::hash::Hash;

use eframe::egui::collapsing_header::CollapsingState;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureId,
    Ui, Vec2, pos2, vec2,
};

use super::app_visuals::AppVisual;
use super::glyphs::{self, Glyph};
use super::theme;

pub const WIDE: f32 = 720.0;

pub fn is_wide(ui: &Ui) -> bool {
    ui.available_width() >= WIDE
}

pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(theme::RADIUS)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

pub fn section_header(ui: &mut Ui, glyph: Glyph, title: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        glyphs::paint(ui.painter(), rect, glyph, theme::TEXT_FAINT);
        ui.label(egui::RichText::new(title).font(theme::semibold(11.0)).color(theme::TEXT_FAINT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(theme::regular(11.5)).color(theme::TEXT_FAINT));
}

const SEGMENT_PAD: Vec2 = vec2(10.0, 4.0);

fn segment_galleys(ui: &Ui, labels: impl Iterator<Item = &'static str>) -> Vec<std::sync::Arc<egui::Galley>> {
    labels.map(|label| ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(11.5), theme::TEXT)).collect()
}

pub fn segmented_width(ui: &Ui, labels: &[&'static str]) -> f32 {
    segment_galleys(ui, labels.iter().copied()).iter().map(|g| g.size().x + SEGMENT_PAD.x * 2.0).sum::<f32>() + 4.0
}

pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &'static str)]) -> bool {
    let pad = SEGMENT_PAD;
    let galleys = segment_galleys(ui, options.iter().map(|(_, label)| *label));
    let height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max) + pad.y * 2.0;
    let width: f32 = galleys.iter().map(|g| g.size().x + pad.x * 2.0).sum::<f32>() + 4.0;
    let salt = options.first().map_or("", |(_, label)| *label);

    let (outer, _) = ui.allocate_exact_size(vec2(width, height + 4.0), Sense::hover());
    ui.painter().rect_filled(outer, CornerRadius::same(255), theme::CARD_RAISED);

    let mut changed = false;
    let mut x = outer.left() + 2.0;
    for (i, ((option, _), galley)) in options.iter().zip(galleys).enumerate() {
        let rect = Rect::from_min_size(pos2(x, outer.top() + 2.0), vec2(galley.size().x + pad.x * 2.0, height));
        x = rect.right();
        let response = ui.interact(rect, ui.scope_id().with(("segmented", salt, i)), Sense::click());
        let selected = *value == *option;
        if selected {
            ui.painter().rect_filled(rect, CornerRadius::same(255), theme::SELECTED);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(255), theme::BORDER);
        }
        let color = if selected { theme::TEXT } else { theme::TEXT_DIM };
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
    }
    changed
}

pub fn avatar(painter: &Painter, center: Pos2, radius: f32, icon: Option<TextureId>, name: &str, fill: Color32) {
    painter.circle_filled(center, radius, fill);
    match icon {
        Some(texture) => {
            let rect = Rect::from_center_size(center, vec2(radius, radius) * 1.25);
            painter.image(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            let letter = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            painter.text(center, Align2::CENTER_CENTER, letter, theme::semibold(radius), theme::text_on(fill));
        }
    }
}

pub fn button(ui: &mut Ui, glyph: Option<Glyph>, text: &str, full_width: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::regular(13.0), theme::TEXT);
    let icon_width = if glyph.is_some() { 22.0 } else { 0.0 };
    let width = if full_width { ui.available_width() } else { galley.size().x + icon_width + 28.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    let fill = if response.hovered() { theme::HOVER } else { theme::CARD_RAISED };
    ui.painter().rect_filled(rect, 10, fill);
    let content_width = galley.size().x + icon_width;
    let left = if full_width { rect.left() + 14.0 } else { rect.center().x - content_width / 2.0 };
    if let Some(glyph) = glyph {
        let icon = Rect::from_center_size(pos2(left + 7.0, rect.center().y), vec2(14.0, 14.0));
        glyphs::paint(ui.painter(), icon, glyph, theme::ACCENT);
    }
    ui.painter().galley(pos2(left + icon_width, rect.center().y - galley.size().y / 2.0), galley, theme::TEXT);
    response
}

pub fn link(ui: &mut Ui, text: &str) -> Response {
    let response = ui.add(
        egui::Label::new(egui::RichText::new(text).font(theme::semibold(11.5)).color(theme::ACCENT))
            .sense(Sense::click()),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn fitted_text(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(1.0));
    let galley = painter.layout_job(job);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

pub struct ListRow<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub value: String,
    pub secondary: String,
    pub secondary_color: Color32,
    pub fraction: Option<f32>,
    pub visual: AppVisual,
    pub selected: bool,
}

pub fn list_row(ui: &mut Ui, row: ListRow) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    let painter = ui.painter();
    if row.selected {
        painter.rect_filled(rect, 12, row.visual.accent.gamma_multiply(0.14));
        painter.rect_stroke(rect, 12, Stroke::new(1.0, row.visual.accent.gamma_multiply(0.45)), StrokeKind::Inside);
    } else if response.hovered() {
        painter.rect_filled(rect, 12, theme::CARD_RAISED);
    }

    let inner = rect.shrink2(vec2(8.0, 7.0));
    let (cy, radius) = (inner.center().y, 15.0);
    let badge = pos2(inner.left() + radius, cy);
    avatar(painter, badge, radius, row.visual.icon, row.title, theme::CARD_RAISED);

    let right = inner.right();
    let value_rect =
        painter.text(pos2(right, cy - 1.0), Align2::RIGHT_BOTTOM, &row.value, theme::semibold(13.0), theme::TEXT);
    let secondary_rect = painter.text(
        pos2(right, cy + 2.0),
        Align2::RIGHT_TOP,
        &row.secondary,
        theme::regular(11.0),
        row.secondary_color,
    );

    let text_x = badge.x + radius + 10.0;
    let text_width = value_rect.left().min(secondary_rect.left()) - 12.0 - text_x;
    fitted_text(
        painter,
        pos2(text_x, cy - 1.0),
        Align2::LEFT_BOTTOM,
        row.title,
        theme::semibold(13.5),
        theme::TEXT,
        text_width,
    );
    fitted_text(
        painter,
        pos2(text_x, cy + 1.0),
        Align2::LEFT_TOP,
        row.subtitle,
        theme::regular(11.0),
        theme::TEXT_FAINT,
        text_width,
    );

    if let Some(fraction) = row.fraction {
        let track = Rect::from_min_size(pos2(text_x, inner.bottom()), vec2(text_width.max(0.0), 2.5));
        painter.rect_filled(track, 2, theme::CARD_RAISED);
        let filled = Rect::from_min_size(track.min, vec2(track.width() * fraction.clamp(0.02, 1.0), track.height()));
        painter.rect_filled(filled, 2, row.visual.accent);
    }
    response
}

pub fn reveal<R>(ui: &mut Ui, salt: impl Hash + Debug, open: bool, add_body: impl FnOnce(&mut Ui) -> R) {
    let id = ui.make_persistent_id(salt);
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, false);
    state.set_open(open);
    state.show_body_unindented(ui, add_body);
}

pub fn hover_reveal(
    ui: &mut Ui,
    salt: impl Hash + Debug + Copy,
    pinned: bool,
    header: impl FnOnce(&mut Ui) -> Response,
    body: impl FnOnce(&mut Ui),
) -> Response {
    let id = ui.make_persistent_id(salt);
    let was_hovered = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let scope = ui.scope(|ui| {
        let header = header(ui);
        reveal(ui, (salt, "body"), was_hovered || pinned, body);
        header
    });
    let hovered = ui.rect_contains_pointer(scope.response.rect);
    if hovered != was_hovered {
        ui.ctx().data_mut(|d| d.insert_temp(id, hovered));
        ui.ctx().request_repaint();
    }
    scope.inner
}

pub fn stat(ui: &mut Ui, label: &str, value: &str, accent: Color32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12, theme::CARD_RAISED);
    let inner = rect.shrink2(vec2(12.0, 9.0));
    painter.text(inner.left_top(), Align2::LEFT_TOP, label, theme::regular(11.0), theme::TEXT_FAINT);
    fitted_text(painter, inner.left_bottom(), Align2::LEFT_BOTTOM, value, theme::semibold(17.0), accent, inner.width());
}
