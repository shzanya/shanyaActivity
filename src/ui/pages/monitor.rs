use std::cmp::Ordering;
use std::path::Path;

use eframe::egui::{Align2, Button, CursorIcon, Rect, Response, Sense, Ui, pos2, vec2};

use super::{KillRequest, PageCtx, ProcessSort, show_more};
use crate::format;
use crate::history::percent as share;
use crate::i18n::{self, t};
use crate::monitor::{MonitorState, ProcessGroup};
use crate::tracker::own_exe_name;
use crate::ui::app_visuals::AppVisual;
use crate::ui::charts::{self, Tile};
use crate::ui::glyphs::{self, Glyph};
use crate::ui::metrics_view;
use crate::ui::theme;
use crate::ui::widgets::{self, ListRow};
use crate::win::drives::Drive;
use crate::win::shell;

const COMPACT_ROWS: usize = 10;
const WIDE_ROWS: usize = 24;
const UNMEASURED: &str = "—";
const COLUMN: f32 = 96.0;
const DRIVE_WARNING: f32 = 90.0;

pub fn show(ui: &mut Ui, cx: &mut PageCtx, state: &MonitorState) {
    if metrics_view::show(ui, &state.system, cx.view.drives_open) {
        cx.view.drives_open = !cx.view.drives_open;
    }
    widgets::reveal(ui, "drives", cx.view.drives_open, |ui| {
        drives(ui, &state.drives);
        ui.add_space(theme::GAP);
    });
    processes(ui, cx, state);
}

fn drives(ui: &mut Ui, drives: &[Drive]) {
    let text = t();
    widgets::card(ui, |ui| {
        widgets::section_header(ui, Glyph::Disk, text.drives, |_| {});
        ui.add_space(4.0);
        if drives.is_empty() {
            widgets::hint(ui, text.collecting);
        }
        for drive in drives {
            if drive_row(ui, drive).clicked() {
                shell::open(&drive.root);
            }
        }
    });
}

fn drive_row(ui: &mut Ui, drive: &Drive) -> Response {
    let text = t();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 12, theme::CARD_RAISED);
    }
    let inner = rect.shrink2(vec2(10.0, 8.0));
    let icon = Rect::from_center_size(pos2(inner.left() + 12.0, inner.center().y), vec2(20.0, 20.0));
    glyphs::paint(painter, icon, Glyph::Disk, theme::DISK);

    let label = match (drive.label.is_empty(), drive.removable) {
        (false, _) => drive.label.as_str(),
        (true, true) => text.drive_removable,
        (true, false) => text.local_disk,
    };
    let x = icon.right() + 12.0;
    let used = share(drive.used, drive.total);
    let amount = format!("{} / {}", format::size(drive.used), format::size(drive.total));
    let amount_rect = painter.text(inner.right_top(), Align2::RIGHT_TOP, amount, theme::semibold(13.0), theme::TEXT);
    let title = format!("{} {label}", drive.letter);
    let width = amount_rect.left() - x - 12.0;
    widgets::fitted_text(
        painter,
        pos2(x, inner.top()),
        Align2::LEFT_TOP,
        &title,
        theme::semibold(13.0),
        theme::TEXT,
        width,
    );

    let free = i18n::fill(
        text.drive_free,
        &[("free", &format::size(drive.total - drive.used)), ("total", &format::size(drive.total))],
    );
    let free_rect =
        painter.text(inner.right_bottom(), Align2::RIGHT_BOTTOM, free, theme::regular(11.0), theme::TEXT_FAINT);
    let track = Rect::from_min_max(pos2(x, inner.bottom() - 6.0), pos2(free_rect.left() - 12.0, inner.bottom() - 2.0));
    painter.rect_filled(track, 2, theme::CARD_RAISED);
    let color = if used >= DRIVE_WARNING { theme::DISK } else { theme::ACCENT };
    painter.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * used / 100.0, track.height())), 2, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn processes(ui: &mut Ui, cx: &mut PageCtx, state: &MonitorState) {
    let text = t();
    let sort = cx.view.process_sort;
    let mut groups: Vec<&ProcessGroup> =
        state.groups.iter().filter(|g| cx.settings.monitor_self || g.exe != own_exe_name()).collect();
    groups.sort_by(|a, b| metric(b, sort).partial_cmp(&metric(a, sort)).unwrap_or(Ordering::Equal));
    let total: f32 = groups.iter().filter_map(|g| metric(g, sort)).sum::<f32>().max(f32::EPSILON);
    let wide = widgets::is_wide(ui);

    widgets::card(ui, |ui| {
        let title = format!("{} · {}", text.processes, state.processes);
        widgets::section_header(ui, Glyph::Grid, &title, |ui| {
            widgets::segmented(
                ui,
                &mut cx.view.process_sort,
                &[(ProcessSort::Cpu, "CPU"), (ProcessSort::Gpu, "GPU"), (ProcessSort::Memory, text.ram)],
            );
        });
        ui.add_space(8.0);

        if state.groups.is_empty() {
            widgets::hint(ui, text.collecting);
            return;
        }

        let ctx = ui.ctx().clone();
        let top: Vec<&ProcessGroup> = groups.iter().take(3).copied().collect();
        let tiles: Vec<Tile> = top
            .iter()
            .map(|g| {
                let (value, unit) = split_value(primary(g, sort));
                Tile {
                    title: &g.name,
                    subtitle: &g.exe,
                    value,
                    unit,
                    caption: secondary(g, sort),
                    weight: metric(g, sort).unwrap_or(0.0) / total,
                    visual: cx.visuals.get(&ctx, &g.path, &g.name),
                }
            })
            .collect();
        let responses = charts::treemap(ui, &tiles, if wide { 220.0 } else { 196.0 }, text.no_data);
        for (response, group) in responses.iter().zip(&top) {
            process_menu(response, group, cx);
        }
        ui.add_space(8.0);

        let limit = if cx.view.show_all {
            usize::MAX
        } else if wide {
            WIDE_ROWS
        } else {
            COMPACT_ROWS
        };
        let leader = groups.first().and_then(|g| metric(g, sort)).unwrap_or(0.0).max(f32::EPSILON);
        if wide {
            table_header(ui, &mut cx.view.process_sort);
        }
        for group in groups.iter().take(limit) {
            let visual = cx.visuals.get(&ctx, &group.path, &group.name);
            let fraction = metric(group, sort).map(|m| m / leader);
            let subtitle = match group.count {
                1 => group.exe.clone(),
                n => format!("{} · {}", group.exe, i18n::fill(text.process_count, &[("n", &n.to_string())])),
            };
            let response = if wide {
                table_row(ui, group, &subtitle, visual, sort, fraction)
            } else {
                let row = ListRow {
                    title: &group.name,
                    subtitle: &subtitle,
                    value: primary(group, sort),
                    secondary: secondary(group, sort),
                    secondary_color: theme::TEXT_FAINT,
                    fraction,
                    visual,
                    selected: false,
                };
                widgets::list_row(ui, row)
            };
            process_menu(&response, group, cx);
        }
        show_more(ui, &mut cx.view.show_all, groups.len().saturating_sub(limit));
    });
}

fn process_menu(response: &Response, group: &ProcessGroup, cx: &mut PageCtx) {
    let text = t();
    let has_path = !group.path.is_empty();
    let killable = !group.instances.is_empty() && group.exe != own_exe_name();
    response.context_menu(|ui| {
        ui.set_min_width(210.0);
        ui.label(eframe::egui::RichText::new(&group.name).font(theme::semibold(12.5)).color(theme::TEXT_DIM));
        ui.separator();
        if ui.add_enabled(killable, Button::new(text.end_task)).clicked() {
            cx.view.pending_kill = Some(KillRequest { name: group.name.clone(), instances: group.instances.clone() });
        }
        ui.separator();
        if ui.add_enabled(has_path, Button::new(text.open_location)).clicked() {
            shell::reveal_in_explorer(Path::new(&group.path));
        }
        if ui.add_enabled(has_path, Button::new(text.properties)).clicked() {
            shell::show_properties(Path::new(&group.path));
        }
        if ui.button(text.search_online).clicked() {
            shell::search_online(&group.exe);
        }
        ui.separator();
        if ui.add_enabled(has_path, Button::new(text.copy_path)).clicked() {
            ui.ctx().copy_text(group.path.clone());
        }
        if ui.button(text.copy_name).clicked() {
            ui.ctx().copy_text(group.exe.clone());
        }
    });
}

fn table_header(ui: &mut Ui, sort: &mut ProcessSort) {
    let text = t();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text.column_app,
        theme::semibold(10.5),
        theme::TEXT_FAINT,
    );
    let mut right = rect.right() - 8.0;
    painter.text(
        pos2(right, rect.center().y),
        Align2::RIGHT_CENTER,
        text.column_count,
        theme::semibold(10.5),
        theme::TEXT_FAINT,
    );
    right -= COLUMN * 0.7;
    let sortable = [(ProcessSort::Cpu, "CPU"), (ProcessSort::Gpu, "GPU"), (ProcessSort::Memory, text.ram)];
    for (option, label) in sortable.into_iter().rev() {
        let cell = Rect::from_min_max(pos2(right - COLUMN, rect.top()), pos2(right, rect.bottom()));
        let response = ui.interact(cell, ui.scope_id().with(("sort", label)), Sense::click());
        let active = *sort == option;
        let color = if active {
            theme::ACCENT
        } else if response.hovered() {
            theme::TEXT_DIM
        } else {
            theme::TEXT_FAINT
        };
        let label = if active { format!("{label} ↓") } else { label.to_owned() };
        ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, label, theme::semibold(10.5), color);
        if response.clicked() {
            *sort = option;
        }
        right -= COLUMN;
    }
}

fn table_row(
    ui: &mut Ui,
    group: &ProcessGroup,
    subtitle: &str,
    visual: AppVisual,
    sort: ProcessSort,
    fraction: Option<f32>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 10, theme::CARD_RAISED);
    }
    let inner = rect.shrink2(vec2(8.0, 6.0));
    let cy = inner.center().y;

    let mut right = inner.right();
    painter.text(
        pos2(right, cy),
        Align2::RIGHT_CENTER,
        group.count.to_string(),
        theme::regular(12.5),
        theme::TEXT_FAINT,
    );
    right -= COLUMN * 0.7;
    let cells = [
        (ProcessSort::Cpu, percent(group.cpu)),
        (ProcessSort::Gpu, percent(group.gpu)),
        (ProcessSort::Memory, primary(group, ProcessSort::Memory)),
    ];
    for (option, value) in cells.into_iter().rev() {
        let (font, color) =
            if option == sort { (theme::semibold(13.0), theme::TEXT) } else { (theme::regular(12.5), theme::TEXT_DIM) };
        painter.text(pos2(right, cy), Align2::RIGHT_CENTER, value, font, color);
        right -= COLUMN;
    }

    let badge = pos2(inner.left() + 14.0, cy);
    widgets::avatar(painter, badge, 14.0, visual.icon, &group.name, theme::CARD_RAISED);
    let text_x = badge.x + 24.0;
    let width = right - text_x - 16.0;
    widgets::fitted_text(
        painter,
        pos2(text_x, cy - 1.0),
        Align2::LEFT_BOTTOM,
        &group.name,
        theme::semibold(13.0),
        theme::TEXT,
        width,
    );
    widgets::fitted_text(
        painter,
        pos2(text_x, cy + 1.0),
        Align2::LEFT_TOP,
        subtitle,
        theme::regular(11.0),
        theme::TEXT_FAINT,
        width,
    );
    if let Some(fraction) = fraction {
        let track = Rect::from_min_size(pos2(text_x, inner.bottom() + 1.0), vec2(width.min(220.0), 2.0));
        painter.rect_filled(
            Rect::from_min_size(track.min, vec2(track.width() * fraction.clamp(0.02, 1.0), 2.0)),
            1,
            visual.accent,
        );
    }
    response
}

fn metric(group: &ProcessGroup, sort: ProcessSort) -> Option<f32> {
    match sort {
        ProcessSort::Cpu => group.cpu,
        ProcessSort::Gpu => group.gpu,
        ProcessSort::Memory => group.memory.map(|m| m as f32),
    }
}

fn primary(group: &ProcessGroup, sort: ProcessSort) -> String {
    match sort {
        ProcessSort::Cpu => percent(group.cpu),
        ProcessSort::Gpu => percent(group.gpu),
        ProcessSort::Memory => group.memory.map_or_else(|| UNMEASURED.to_owned(), format::memory),
    }
}

fn secondary(group: &ProcessGroup, sort: ProcessSort) -> String {
    match sort {
        ProcessSort::Cpu => {
            format!("{} {}", t().ram, group.memory.map_or_else(|| UNMEASURED.to_owned(), format::memory))
        }
        ProcessSort::Gpu | ProcessSort::Memory => format!("CPU {}", percent(group.cpu)),
    }
}

fn percent(value: Option<f32>) -> String {
    value.map_or_else(|| UNMEASURED.to_owned(), |v| format!("{} %", format::percent(v)))
}

fn split_value(text: String) -> (String, String) {
    match text.rsplit_once(' ') {
        Some((value, unit)) if !value.is_empty() && value != "<1" => (value.to_owned(), unit.to_owned()),
        _ => (text, String::new()),
    }
}
