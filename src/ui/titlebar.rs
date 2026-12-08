use eframe::egui::{Align, Align2, Color32, Layout, Rect, Sense, Ui, UiBuilder, ViewportCommand, pos2, vec2};

use super::glyphs::{self, Glyph};
use super::pages::Mode;
use super::{theme, widgets};
use crate::i18n::t;

pub const HEIGHT: f32 = 48.0;
const DOT_RADIUS: f32 = 6.5;
const DOT_IDLE: Color32 = Color32::from_rgb(74, 62, 78);

pub enum TitleAction {
    Close,
    ToggleExpanded,
    ToggleSettings,
    SwitchMode(Mode),
}

pub fn show(ui: &mut Ui, mode: Mode, settings_open: bool) -> Option<TitleAction> {
    let text = t();
    let ctx = ui.ctx().clone();
    let (bar, drag) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click_and_drag());
    let mut action = None;
    if drag.double_clicked() {
        action = Some(TitleAction::ToggleExpanded);
    } else if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let lights = Rect::from_min_size(pos2(bar.left() + 12.0, bar.top()), vec2(64.0, HEIGHT));
    let lit = ui.rect_contains_pointer(lights);
    let dots = [
        (Glyph::Close, Color32::from_rgb(255, 95, 87), text.close),
        (Glyph::Minimize, Color32::from_rgb(254, 188, 46), text.minimize),
        (Glyph::Plus, Color32::from_rgb(40, 200, 64), text.expand),
    ];
    for (i, (glyph, color, tip)) in dots.into_iter().enumerate() {
        let center = pos2(bar.left() + 22.0 + i as f32 * 20.0, bar.center().y);
        let hit = Rect::from_center_size(center, vec2(18.0, 22.0));
        let response = ui.interact(hit, ui.scope_id().with(("light", i)), Sense::click()).on_hover_text(tip);
        ui.painter().circle_filled(center, DOT_RADIUS, if lit { color } else { DOT_IDLE });
        if lit {
            glyphs::paint(
                ui.painter(),
                Rect::from_center_size(center, vec2(7.0, 7.0)),
                glyph,
                Color32::from_black_alpha(150),
            );
        }
        if response.clicked() {
            action = Some(match glyph {
                Glyph::Close => TitleAction::Close,
                Glyph::Minimize => {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    continue;
                }
                _ => TitleAction::ToggleExpanded,
            });
        }
    }

    let title = pos2(bar.left() + 86.0, bar.center().y);
    let title_rect =
        ui.painter().text(title, Align2::LEFT_CENTER, "shanyaActivity", theme::semibold(15.5), theme::TEXT);

    let gear = Rect::from_center_size(pos2(bar.right() - 24.0, bar.center().y), vec2(28.0, 28.0));
    let gear_response = ui.interact(gear, ui.scope_id().with("gear"), Sense::click()).on_hover_text(text.settings);
    if gear_response.hovered() || settings_open {
        ui.painter().rect_filled(gear, 9, theme::CARD_RAISED);
    }
    let gear_color = if settings_open { theme::ACCENT } else { theme::TEXT_DIM };
    glyphs::paint(ui.painter(), gear.shrink(6.0), Glyph::Gear, gear_color);
    if gear_response.clicked() {
        action = Some(TitleAction::ToggleSettings);
    }

    let labels = [text.mode_time, text.mode_processes];
    let switch_width = widgets::segmented_width(ui, &labels);
    let switch_left = gear.left() - 8.0 - switch_width;
    if switch_left > title_rect.right() + 12.0 {
        let area = Rect::from_min_size(pos2(switch_left, bar.center().y - 13.0), vec2(switch_width, 26.0));
        let mut selected = mode;
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::segmented(ui, &mut selected, &[(Mode::Time, labels[0]), (Mode::Monitor, labels[1])]);
            });
        });
        let reselected = settings_open && ui.rect_contains_pointer(area) && ui.input(|i| i.pointer.any_click());
        if selected != mode || reselected {
            action = Some(TitleAction::SwitchMode(selected));
        }
    }

    action
}
