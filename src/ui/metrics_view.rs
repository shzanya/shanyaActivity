use eframe::egui::{Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::glyphs::{self, Glyph};
use super::{charts, theme, widgets};
use crate::format;
use crate::history::{Series, SystemHistory, percent};
use crate::i18n::{self, t};

const TILE_HEIGHT: f32 = 88.0;
const UNMEASURED: &str = "—";

struct Tile<'a> {
    glyph: Glyph,
    label: &'static str,
    color: Color32,
    value: String,
    unit: String,
    series: &'a Series,
    expandable: Option<bool>,
}

pub fn show(ui: &mut Ui, system: &SystemHistory, drives_open: bool) -> bool {
    let text = t();
    let s = system.latest;
    let percent_tile = |value: Option<f32>| match value {
        Some(v) => (format::percent(v), "%".to_owned()),
        None => (UNMEASURED.to_owned(), String::new()),
    };
    let (cpu, cpu_unit) = percent_tile(s.and_then(|s| s.cpu));
    let (gpu, gpu_unit) = percent_tile(s.and_then(|s| s.gpu));
    let (memory, memory_unit) = match s.filter(|s| s.memory_total > 0) {
        Some(s) => (
            format!("{:.1}", format::gigabytes(s.memory_used)),
            format!("/ {:.0} GB", format::gigabytes(s.memory_total)),
        ),
        None => (UNMEASURED.to_owned(), String::new()),
    };
    let (disk, disk_unit) = match s.filter(|s| s.disk_total > 0) {
        Some(s) => (
            format!("{:.0}", percent(s.disk_used, s.disk_total)),
            i18n::fill(text.disk_of, &[("size", &format::size(s.disk_total))]),
        ),
        None => (UNMEASURED.to_owned(), String::new()),
    };

    let tile = |glyph, label, color, value, unit, series, expandable| Tile {
        glyph,
        label,
        color,
        value,
        unit,
        series,
        expandable,
    };
    let tiles = [
        tile(Glyph::Cpu, "CPU", theme::CPU, cpu, cpu_unit, &system.cpu, None),
        tile(Glyph::Gpu, "GPU", theme::GPU, gpu, gpu_unit, &system.gpu, None),
        tile(Glyph::Memory, text.tile_memory, theme::MEMORY, memory, memory_unit, &system.memory, None),
        tile(Glyph::Disk, text.tile_disk, theme::DISK, disk, disk_unit, &system.disk, Some(drives_open)),
    ];

    let columns = if widgets::is_wide(ui) { 4 } else { 2 };
    let width = (ui.available_width() - theme::GAP * (columns - 1) as f32) / columns as f32;
    let mut toggled = false;
    for row in tiles.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::GAP;
            for tile in row {
                let sense = if tile.expandable.is_some() { Sense::click() } else { Sense::hover() };
                let (rect, response) = ui.allocate_exact_size(vec2(width, TILE_HEIGHT), sense);
                paint_tile(ui, rect, tile, tile.expandable.is_some() && response.hovered());
                if tile.expandable.is_some() {
                    toggled |= response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(text.drives).clicked();
                }
            }
        });
        ui.add_space(theme::GAP - ui.spacing().item_spacing.y);
    }
    toggled
}

fn paint_tile(ui: &Ui, rect: Rect, tile: &Tile, hovered: bool) {
    let painter = ui.painter();
    let fill = if hovered { theme::CARD.lerp_to_gamma(tile.color, 0.06) } else { theme::CARD };
    painter.rect_filled(rect, theme::RADIUS, fill);
    painter.rect_stroke(rect, theme::RADIUS, Stroke::new(1.0, theme::BORDER), StrokeKind::Inside);

    let inner = rect.shrink(13.0);
    let header_y = inner.top() + 9.0;
    let icon = Rect::from_center_size(pos2(inner.left() + 7.0, header_y), vec2(14.0, 14.0));
    glyphs::paint(painter, icon, tile.glyph, tile.color);
    let label = painter.text(
        pos2(inner.left() + 20.0, header_y),
        Align2::LEFT_CENTER,
        tile.label,
        theme::semibold(10.5),
        tile.color,
    );
    if let Some(open) = tile.expandable {
        let chevron = Rect::from_center_size(pos2(label.right() + 9.0, header_y), vec2(10.0, 10.0));
        glyphs::paint(painter, chevron, if open { Glyph::ChevronUp } else { Glyph::ChevronDown }, theme::TEXT_FAINT);
    }

    let baseline = pos2(inner.right(), inner.top() + 18.0);
    let unit = painter.text(baseline, Align2::RIGHT_BOTTOM, &tile.unit, theme::regular(10.5), theme::TEXT_DIM);
    let value_anchor = pos2(unit.left() - if tile.unit.is_empty() { 0.0 } else { 3.0 }, baseline.y + 2.0);
    painter.text(value_anchor, Align2::RIGHT_BOTTOM, &tile.value, theme::semibold(20.0), theme::TEXT);

    let chart = Rect::from_min_max(pos2(inner.left(), inner.top() + 30.0), inner.right_bottom());
    charts::sparkline(painter, chart, tile.series.values(), tile.color);
}
