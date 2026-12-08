use std::path::Path;

use chrono::{Local, Timelike};
use eframe::egui::{Align2, Button, CursorIcon, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use super::{PageCtx, period_switch, show_more};
use crate::format;
use crate::i18n::{self, t};
use crate::model::{CountMode, HOURS};
use crate::stats::{self, AppDetail, AppTotal, DayTotal, Period, Summary};
use crate::tracker::Live;
use crate::ui::app_visuals::AppVisual;
use crate::ui::charts::{self, BarChart, Tile};
use crate::ui::glyphs::{self, Glyph};
use crate::ui::widgets::{self, ListRow};
use crate::ui::{dataset, theme};
use crate::win::shell;

const COMPACT_APPS: usize = 6;
const WIDE_APPS: usize = 14;
const COMPACT_DAYS: i64 = 7;
const WIDE_DAYS: i64 = 30;

pub fn show(ui: &mut Ui, cx: &mut PageCtx) {
    let summary = cx.summary();
    if widgets::is_wide(ui) {
        ui.columns(2, |columns| {
            let [left, right] = columns else { return };
            screen_time(left, cx, &summary);
            left.add_space(theme::GAP);
            apps(left, cx, &summary, WIDE_APPS);
            hourly(right, cx, &summary);
            right.add_space(theme::GAP);
            running(right, cx, true);
            right.add_space(theme::GAP);
            days(right, cx, WIDE_DAYS, true);
        });
    } else {
        screen_time(ui, cx, &summary);
        ui.add_space(theme::GAP);
        running(ui, cx, false);
        ui.add_space(theme::GAP);
        apps(ui, cx, &summary, COMPACT_APPS);
        ui.add_space(theme::GAP);
        days(ui, cx, COMPACT_DAYS, false);
    }
}

fn screen_time(ui: &mut Ui, cx: &mut PageCtx, summary: &Summary) {
    let text = t();
    widgets::card(ui, |ui| {
        widgets::section_header(ui, Glyph::Grid, text.screen_time, |ui| period_switch(ui, &mut cx.view.period));
        ui.add_space(8.0);
        hero(ui, cx, summary);
        ui.add_space(10.0);

        let ctx = ui.ctx().clone();
        let top = &summary.apps[..summary.apps.len().min(3)];
        let tiles: Vec<Tile> = top
            .iter()
            .map(|app| Tile {
                title: &app.name,
                subtitle: &app.exe,
                value: format::percent(summary.share(app.seconds)),
                unit: "%".to_owned(),
                caption: format::duration(app.seconds),
                weight: app.seconds as f32,
                visual: cx.visuals.get(&ctx, &app.path, &app.name),
            })
            .collect();
        let height = if widgets::is_wide(ui) { 232.0 } else { 196.0 };
        for (response, app) in charts::treemap(ui, &tiles, height, text.data_soon).iter().zip(top) {
            if response.clicked() {
                toggle_app(cx, &app.exe);
            }
            app_menu(response, app, cx);
        }
    });
}

fn hero(ui: &mut Ui, cx: &PageCtx, summary: &Summary) {
    let text = t();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        format::duration(summary.screen_seconds),
        theme::semibold(30.0),
        theme::TEXT,
    );
    let caption = match cx.view.period {
        Period::Today => text.today_caption.to_owned(),
        _ => {
            let average = format::duration(summary.screen_seconds / summary.days.max(1) as u64);
            i18n::fill(text.days_average, &[("days", &summary.days.to_string()), ("avg", &average)])
        }
    };
    painter.text(rect.left_bottom(), Align2::LEFT_BOTTOM, caption, theme::regular(11.5), theme::TEXT_FAINT);

    let mode = match cx.settings.count_mode {
        CountMode::Focus => text.pill_focus,
        CountMode::Running => text.pill_running,
    };
    let galley = painter.layout_no_wrap(mode.to_owned(), theme::semibold(11.0), theme::ACCENT);
    let pill = Rect::from_min_size(
        pos2(rect.right() - galley.size().x - 26.0, rect.top() + 4.0),
        vec2(galley.size().x + 26.0, 22.0),
    );
    painter.rect_filled(pill, 11, theme::CRIMSON.gamma_multiply(0.35));
    painter.circle_filled(pos2(pill.left() + 10.0, pill.center().y), 3.0, theme::ACCENT);
    painter.galley(pos2(pill.left() + 18.0, pill.center().y - galley.size().y / 2.0), galley, theme::ACCENT);
}

fn apps(ui: &mut Ui, cx: &mut PageCtx, summary: &Summary, collapsed_limit: usize) {
    let text = t();
    widgets::card(ui, |ui| {
        let title = match cx.settings.count_mode {
            CountMode::Focus => text.apps,
            CountMode::Running => text.open_apps,
        };
        let count = summary.apps.len().to_string();
        widgets::section_header(ui, Glyph::List, title, |ui| widgets::hint(ui, &count));
        ui.add_space(4.0);
        if summary.apps.is_empty() {
            widgets::hint(ui, text.nothing_yet);
        }

        let limit = if cx.view.show_all { usize::MAX } else { collapsed_limit };
        let longest = summary.apps.first().map_or(1, |a| a.seconds.max(1)) as f32;
        for app in summary.apps.iter().take(limit) {
            app_entry(ui, cx, summary, app, longest);
        }
        show_more(ui, &mut cx.view.show_all, summary.apps.len().saturating_sub(limit));
    });
}

fn app_entry(ui: &mut Ui, cx: &mut PageCtx, summary: &Summary, app: &AppTotal, longest: f32) {
    let visual = cx.visuals.get(ui.ctx(), &app.path, &app.name);
    let open = cx.view.open_app.as_deref() == Some(app.exe.as_str());
    let row = ListRow {
        title: &app.name,
        subtitle: &app.exe,
        value: format::duration(app.seconds),
        secondary: format!("{} %", format::percent(summary.share(app.seconds))),
        secondary_color: theme::TEXT_FAINT,
        fraction: Some(app.seconds as f32 / longest),
        visual,
        selected: open,
    };
    let response = widgets::list_row(ui, row);
    if response.clicked() {
        toggle_app(cx, &app.exe);
    }
    app_menu(&response, app, cx);
    widgets::reveal(ui, ("app-detail", &app.exe), open, |ui| app_detail(ui, cx, app, visual));
}

fn app_menu(response: &Response, app: &AppTotal, cx: &mut PageCtx) {
    let text = t();
    let has_path = !app.path.is_empty();
    response.context_menu(|ui| {
        ui.set_min_width(200.0);
        ui.label(eframe::egui::RichText::new(&app.name).font(theme::semibold(12.5)).color(theme::TEXT_DIM));
        ui.separator();
        if ui.add_enabled(has_path, Button::new(text.show_in_explorer)).clicked() {
            shell::reveal_in_explorer(Path::new(&app.path));
        }
        if ui.add_enabled(has_path, Button::new(text.properties)).clicked() {
            shell::show_properties(Path::new(&app.path));
        }
        if ui.button(text.search_online).clicked() {
            shell::search_online(&app.name);
        }
        if ui.button(text.copy_name).clicked() {
            ui.ctx().copy_text(app.name.clone());
        }
        ui.separator();
        if ui.button(text.ignore).clicked() {
            cx.ignore_app(&app.exe);
        }
    });
}

fn app_detail(ui: &mut Ui, cx: &mut PageCtx, app: &AppTotal, visual: AppVisual) {
    let text = t();
    let detail = AppDetail::compute(&cx.data.days(cx.live, cx.view.period), &app.exe, cx.settings.count_mode);
    indent(ui, |ui| {
        ui.add_space(6.0);
        let labels = hour_labels();
        charts::bar_chart(
            ui,
            BarChart { values: &detail.hourly, color: visual.accent, height: 74.0, highlight: None, labels: &labels },
            |h| format!("{h:02}:00–{:02}:00 · {}", (h + 1) % HOURS, format::duration(detail.hourly[h])),
        );
        let width = (ui.available_width() - theme::GAP) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::GAP;
            let average = format::duration(detail.average_per_active_day());
            widgets::stat(ui, text.average_per_day, &average, visual.accent, width);
            widgets::stat(ui, text.active_days, &detail.active_days.to_string(), visual.accent, width);
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if !app.path.is_empty() && widgets::button(ui, Some(Glyph::Folder), text.show_in_explorer, false).clicked()
            {
                shell::reveal_in_explorer(Path::new(&app.path));
            }
            if widgets::button(ui, Some(Glyph::EyeOff), text.ignore, false).clicked() {
                cx.ignore_app(&app.exe);
            }
        });
        ui.add_space(8.0);
    });
}

fn hourly(ui: &mut Ui, cx: &PageCtx, summary: &Summary) {
    widgets::card(ui, |ui| {
        widgets::section_header(ui, Glyph::Calendar, t().by_hour, |_| {});
        ui.add_space(6.0);
        let labels = hour_labels();
        let current_hour = (cx.view.period == Period::Today).then(|| Local::now().hour() as usize);
        charts::bar_chart(
            ui,
            BarChart {
                values: &summary.hourly,
                color: theme::ACCENT,
                height: 124.0,
                highlight: current_hour,
                labels: &labels,
            },
            |h| format!("{h:02}:00–{:02}:00 · {}", (h + 1) % HOURS, format::duration(summary.hourly[h])),
        );
    });
}

fn running(ui: &mut Ui, cx: &mut PageCtx, always_open: bool) {
    let text = t();
    let live = cx.live;
    let ctx = ui.ctx().clone();
    let visuals: Vec<AppVisual> = live.running.iter().map(|r| cx.visuals.get(&ctx, &r.app.path, &r.app.name)).collect();
    let now = Local::now();

    widgets::card(ui, |ui| {
        let header = |ui: &mut Ui| running_header(ui, live, &visuals, always_open);
        let body = |ui: &mut Ui| {
            ui.add_space(4.0);
            if live.running.is_empty() {
                widgets::hint(ui, text.no_windows);
            }
            for (entry, visual) in live.running.iter().zip(&visuals) {
                let uptime = entry.started.map(|s| (now - s).num_seconds().max(0) as u64);
                let subtitle = entry.started.map_or_else(
                    || entry.app.exe.clone(),
                    |s| i18n::fill(text.open_since, &[("time", &s.format("%H:%M").to_string())]),
                );
                let row = ListRow {
                    title: &entry.app.name,
                    subtitle: &subtitle,
                    value: uptime.map_or_else(|| "—".to_owned(), format::duration),
                    secondary: if entry.focused { text.focused.to_owned() } else { entry.app.exe.clone() },
                    secondary_color: if entry.focused { theme::OK } else { theme::TEXT_FAINT },
                    fraction: None,
                    visual: *visual,
                    selected: false,
                };
                widgets::list_row(ui, row);
            }
        };
        let pinned = always_open || cx.view.running_pinned;
        if widgets::hover_reveal(ui, "running-apps", pinned, header, body).clicked() && !always_open {
            cx.view.running_pinned = !cx.view.running_pinned;
        }
    });
}

fn running_header(ui: &mut Ui, live: &Live, visuals: &[AppVisual], always_open: bool) -> Response {
    let text = t();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let painter = ui.painter();
    let icon = Rect::from_center_size(pos2(rect.left() + 7.0, rect.center().y), vec2(14.0, 14.0));
    glyphs::paint(painter, icon, Glyph::Window, theme::TEXT_FAINT);
    let title = format!("{} · {}", text.running, live.running.len());
    let title_rect = painter.text(
        pos2(rect.left() + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::semibold(11.0),
        theme::TEXT_FAINT,
    );

    let mut x = rect.right() - 12.0;
    for (entry, visual) in live.running.iter().zip(visuals).take(6).rev() {
        widgets::avatar(painter, pos2(x, rect.center().y), 11.0, visual.icon, &entry.app.name, theme::CARD_RAISED);
        painter.circle_stroke(pos2(x, rect.center().y), 11.5, Stroke::new(2.0, theme::CARD));
        x -= 16.0;
    }
    if !always_open {
        let names: Vec<&str> = live.running.iter().take(2).map(|r| r.app.name.as_str()).collect();
        let more = live.running.len().saturating_sub(names.len());
        let summary = match more {
            0 => names.join(", "),
            n => i18n::fill(text.and_more, &[("names", &names.join(", ")), ("n", &n.to_string())]),
        };
        let width = x - 14.0 - title_rect.right() - 12.0;
        let anchor = pos2(title_rect.right() + 12.0, rect.center().y);
        widgets::fitted_text(
            painter,
            anchor,
            Align2::LEFT_CENTER,
            &summary,
            theme::regular(11.5),
            theme::TEXT_DIM,
            width,
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn days(ui: &mut Ui, cx: &mut PageCtx, count: i64, wide: bool) {
    let text = t();
    let today = cx.live.today.date;
    let totals = {
        let days = cx.data.days(cx.live, Period::Month);
        stats::last_days(&days, today, count, cx.settings.count_mode, |exe| dataset::is_hidden(cx.settings, exe))
    };
    let active: Vec<u64> = totals.iter().map(|d| d.screen_seconds).filter(|s| *s > 0).collect();
    let average = active.iter().sum::<u64>() / active.len().max(1) as u64;
    let longest = totals.iter().map(|d| d.screen_seconds).max().unwrap_or(0).max(1) as f32;

    widgets::card(ui, |ui| {
        let label = i18n::fill(text.on_average, &[("avg", &format::duration(average))]);
        widgets::section_header(ui, Glyph::Calendar, text.days, |ui| widgets::hint(ui, &label));
        ui.add_space(4.0);

        if wide {
            let values: Vec<u64> = totals.iter().map(|d| d.screen_seconds).collect();
            let labels: Vec<(usize, String)> =
                (0..totals.len()).step_by(7).map(|i| (i, format::date_short(totals[i].date))).collect();
            let highlight = cx.view.pinned_day.and_then(|day| totals.iter().position(|d| d.date == day));
            let chart = BarChart { values: &values, color: theme::ACCENT, height: 110.0, highlight, labels: &labels };
            let clicked = charts::bar_chart(ui, chart, |i| {
                format!("{} · {}", format::date_long(totals[i].date), format::duration(totals[i].screen_seconds))
            });
            if let Some(i) = clicked {
                cx.view.pinned_day = Some(totals[i].date);
            }
            ui.add_space(6.0);
        }

        let ctx = ui.ctx().clone();
        let rows = if wide { totals.len() } else { COMPACT_DAYS as usize };
        for day in totals.iter().rev().take(rows) {
            let visuals: Vec<AppVisual> = day.top_apps.iter().map(|a| cx.visuals.get(&ctx, &a.path, &a.name)).collect();
            let pinned = cx.view.pinned_day == Some(day.date);
            let header = |ui: &mut Ui| day_header(ui, day, visuals.first().copied(), longest, pinned);
            let body = |ui: &mut Ui| day_apps(ui, day, &visuals);
            if widgets::hover_reveal(ui, ("day", day.date), pinned, header, body).clicked() {
                cx.view.pinned_day = if pinned { None } else { Some(day.date) };
            }
        }
    });
}

fn day_header(ui: &mut Ui, day: &DayTotal, top: Option<AppVisual>, longest: f32, pinned: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let painter = ui.painter();
    if pinned {
        painter.rect_filled(rect, 10, theme::CRIMSON.gamma_multiply(0.3));
    } else if response.hovered() {
        painter.rect_filled(rect, 10, theme::CARD_RAISED);
    }
    let inner = rect.shrink2(vec2(10.0, 6.0));
    let color = if day.screen_seconds == 0 { theme::TEXT_FAINT } else { theme::TEXT };
    painter.text(inner.left_top(), Align2::LEFT_TOP, format::date_long(day.date), theme::semibold(13.0), color);
    painter.text(
        inner.right_top(),
        Align2::RIGHT_TOP,
        format::duration(day.screen_seconds),
        theme::semibold(13.0),
        color,
    );

    let track = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 3.0), pos2(inner.right(), inner.bottom()));
    painter.rect_filled(track, 2, theme::CARD_RAISED);
    let filled =
        Rect::from_min_size(track.min, vec2(track.width() * day.screen_seconds as f32 / longest, track.height()));
    painter.rect_filled(filled, 2, top.map_or(theme::ACCENT, |v| v.accent));
    response
}

fn day_apps(ui: &mut Ui, day: &DayTotal, visuals: &[AppVisual]) {
    if day.top_apps.is_empty() {
        indent(ui, |ui| widgets::hint(ui, t().day_empty));
        return;
    }
    for (app, visual) in day.top_apps.iter().zip(visuals) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let painter = ui.painter();
        let badge = pos2(rect.left() + 22.0, rect.center().y);
        widgets::avatar(painter, badge, 9.0, visual.icon, &app.name, theme::CARD_RAISED);
        let time = painter.text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            format::duration(app.seconds),
            theme::regular(11.5),
            theme::TEXT_DIM,
        );
        let width = time.left() - badge.x - 24.0;
        let anchor = pos2(badge.x + 16.0, rect.center().y);
        widgets::fitted_text(painter, anchor, Align2::LEFT_CENTER, &app.name, theme::regular(12.5), theme::TEXT, width);
    }
    ui.add_space(4.0);
}

fn toggle_app(cx: &mut PageCtx, exe: &str) {
    cx.view.open_app = if cx.view.open_app.as_deref() == Some(exe) { None } else { Some(exe.to_owned()) };
}

fn hour_labels() -> Vec<(usize, String)> {
    [0, 6, 12, 18].map(|h| (h, format!("{h:02}"))).into()
}

fn indent(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    eframe::egui::Frame::new()
        .inner_margin(eframe::egui::Margin { left: 12, right: 6, top: 0, bottom: 0 })
        .show(ui, add);
}
