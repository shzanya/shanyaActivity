use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::app_visuals::AppVisual;
use super::{theme, widgets};
use crate::history::HISTORY_LEN;

pub fn sparkline(painter: &Painter, rect: Rect, values: impl ExactSizeIterator<Item = Option<f32>>, color: Color32) {
    let step = rect.width() / (HISTORY_LEN - 1) as f32;
    let offset = HISTORY_LEN - values.len();
    let to_point = |i: usize, v: f32| {
        pos2(rect.left() + (offset + i) as f32 * step, rect.bottom() - v.clamp(0.0, 100.0) / 100.0 * rect.height())
    };

    let mut runs: Vec<Vec<Pos2>> = vec![Vec::new()];
    for (i, value) in values.enumerate() {
        match value {
            Some(v) => runs.last_mut().expect("at least one run").push(to_point(i, v)),
            None if !runs.last().is_some_and(Vec::is_empty) => runs.push(Vec::new()),
            None => {}
        }
    }

    for run in runs.iter().filter(|r| !r.is_empty()) {
        let mut mesh = Mesh::default();
        for (i, p) in run.iter().enumerate() {
            mesh.colored_vertex(*p, color.gamma_multiply(0.28));
            mesh.colored_vertex(pos2(p.x, rect.bottom()), Color32::TRANSPARENT);
            if i > 0 {
                let base = (i as u32 - 1) * 2;
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 2, base + 3);
            }
        }
        painter.add(Shape::mesh(mesh));
        if run.len() > 1 {
            painter.add(Shape::line(run.clone(), Stroke::new(1.6, color)));
        }
    }

    if let Some(head) = runs.last().and_then(|r| r.last()) {
        painter.circle_filled(*head, 5.0, color.gamma_multiply(0.25));
        painter.circle_filled(*head, 2.6, color);
    }
}

pub struct BarChart<'a> {
    pub values: &'a [u64],
    pub color: Color32,
    pub height: f32,
    pub highlight: Option<usize>,
    pub labels: &'a [(usize, String)],
}

pub fn bar_chart(ui: &mut Ui, chart: BarChart, tooltip: impl Fn(usize) -> String) -> Option<usize> {
    let n = chart.values.len().max(1);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), chart.height), Sense::click());
    let painter = ui.painter();
    let bars = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 16.0));
    let max = chart.values.iter().copied().max().unwrap_or(0).max(1) as f32;
    let slot = bars.width() / n as f32;
    let gap = (slot * 0.18).clamp(1.0, 4.0);
    let hovered = response.hover_pos().map(|p| (((p.x - bars.left()) / slot).max(0.0) as usize).min(n - 1));

    for (i, &value) in chart.values.iter().enumerate() {
        let x = bars.left() + i as f32 * slot;
        let height = (value as f32 / max * bars.height()).max(2.0);
        let bar =
            Rect::from_min_max(pos2(x + gap / 2.0, bars.bottom() - height), pos2(x + slot - gap / 2.0, bars.bottom()));
        let color = match value {
            0 => theme::CARD_RAISED,
            _ if Some(i) == chart.highlight || Some(i) == hovered => chart.color,
            _ => chart.color.gamma_multiply(0.42),
        };
        painter.rect_filled(bar, 3, color);
    }
    for (i, text) in chart.labels {
        let x = bars.left() + *i as f32 * slot + slot / 2.0;
        painter.text(pos2(x, rect.bottom()), Align2::CENTER_BOTTOM, text, theme::regular(10.0), theme::TEXT_FAINT);
    }

    let clicked = response.clicked().then_some(hovered).flatten();
    if let Some(i) = hovered {
        response.on_hover_text_at_pointer(tooltip(i));
    }
    clicked
}

pub struct Tile<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub value: String,
    pub unit: String,
    pub caption: String,
    pub weight: f32,
    pub visual: AppVisual,
}

pub fn treemap(ui: &mut Ui, tiles: &[Tile], height: f32, empty: &str) -> Vec<Response> {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if tiles.is_empty() {
        ui.painter().rect_filled(area, 16, theme::CARD_RAISED);
        ui.painter().text(area.center(), Align2::CENTER_CENTER, empty, theme::regular(12.0), theme::TEXT_FAINT);
        return Vec::new();
    }

    tiles
        .iter()
        .zip(tile_rects(area, tiles))
        .enumerate()
        .map(|(i, (tile, rect))| {
            let response = ui.interact(rect, ui.scope_id().with(("tile", i)), Sense::click());
            let lift = ui.ctx().animate_bool(response.id, response.hovered());
            paint_tile(ui.painter(), rect.shrink(1.5 * (1.0 - lift)), tile, i == 0);
            response.on_hover_text(format!("{}\n{}", tile.title, tile.caption))
        })
        .collect()
}

fn tile_rects(area: Rect, tiles: &[Tile]) -> Vec<Rect> {
    if tiles.len() == 1 {
        return vec![area];
    }
    let gap = theme::GAP / 2.0;
    let split = area.left() + area.width() * 0.56;
    let mut rects = vec![Rect::from_min_max(area.min, pos2(split - gap, area.bottom()))];

    let rest = &tiles[1..];
    let total: f32 = rest.iter().map(|t| t.weight.max(0.01)).sum();
    let min_height = 46.0;
    let usable = area.height() - gap * 2.0 * (rest.len() - 1) as f32;
    let flexible = (usable - min_height * rest.len() as f32).max(0.0);
    let mut y = area.top();
    for tile in rest {
        let h = min_height + flexible * tile.weight.max(0.01) / total;
        rects.push(Rect::from_min_max(pos2(split + gap, y), pos2(area.right(), y + h)));
        y += h + gap * 2.0;
    }
    rects
}

fn paint_tile(painter: &Painter, rect: Rect, tile: &Tile, hero: bool) {
    let fill = tile.visual.accent;
    let text = theme::text_on(fill);
    let dim = text.gamma_multiply(0.68);
    painter.rect_filled(rect, 18, fill);

    let inner = rect.shrink(12.0);
    let badge_fill = if text == theme::TEXT { theme::CARD } else { Color32::from_rgb(32, 24, 34) };
    let compact = !hero && rect.height() < 62.0;
    let radius = if hero { 15.0 } else { 11.0 };
    let badge = pos2(inner.left() + radius, if compact { inner.center().y } else { inner.top() + radius });
    widgets::avatar(painter, badge, radius, tile.visual.icon, tile.title, badge_fill);
    let name_x = badge.x + radius + 8.0;

    if compact {
        let value = format!("{} {}", tile.value, tile.unit);
        let value_rect =
            painter.text(pos2(inner.right(), badge.y), Align2::RIGHT_CENTER, value, theme::semibold(14.0), text);
        let width = value_rect.left() - name_x - 6.0;
        widgets::fitted_text(
            painter,
            pos2(name_x, badge.y),
            Align2::LEFT_CENTER,
            tile.title,
            theme::semibold(13.0),
            text,
            width,
        );
        return;
    }

    let name_font = theme::semibold(if hero { 17.0 } else { 13.5 });
    widgets::fitted_text(
        painter,
        pos2(name_x, badge.y),
        Align2::LEFT_CENTER,
        tile.title,
        name_font,
        text,
        inner.right() - name_x,
    );
    if hero {
        let subtitle = pos2(inner.left(), badge.y + radius + 6.0);
        widgets::fitted_text(
            painter,
            subtitle,
            Align2::LEFT_TOP,
            tile.subtitle,
            theme::regular(11.0),
            dim,
            inner.width(),
        );
    }

    let big = theme::semibold(if hero { 36.0 } else { 22.0 });
    let value = painter.text(inner.left_bottom(), Align2::LEFT_BOTTOM, &tile.value, big, text);
    let unit_size = if hero { 13.0 } else { 11.0 };
    painter.text(
        pos2(value.right() + 3.0, value.bottom() - value.height() * 0.18),
        Align2::LEFT_BOTTOM,
        &tile.unit,
        theme::semibold(unit_size),
        text,
    );
    if hero || rect.height() >= 100.0 {
        painter.text(
            pos2(inner.left(), value.top() - 2.0),
            Align2::LEFT_BOTTOM,
            &tile.caption,
            theme::regular(11.5),
            dim,
        );
    }
}
