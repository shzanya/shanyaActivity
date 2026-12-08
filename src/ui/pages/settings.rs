use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Rect, RichText, Sense, Slider, TextureHandle, TextureId,
    TextureOptions, Ui, pos2, vec2,
};

use super::PageCtx;
use crate::discord::{self, PresenceImage};
use crate::format;
use crate::i18n::{self, Lang, t};
use crate::model::CountMode;
use crate::stats::Period;
use crate::tracker::Command;
use crate::ui::glyphs::{self, Glyph};
use crate::ui::theme;
use crate::ui::widgets::{self, ListRow, card};
use crate::win;

const SUGGESTIONS: usize = 6;
const DISCORD_CARD: Color32 = Color32::from_rgb(35, 36, 40);
const DISCORD_BUTTON: Color32 = Color32::from_rgb(78, 80, 88);
const DISCORD_GREEN: Color32 = Color32::from_rgb(35, 165, 90);

#[derive(Default)]
pub struct SettingsPage {
    search: String,
    autostart: Option<bool>,
    logo: Option<TextureHandle>,
}

impl SettingsPage {
    pub fn show(&mut self, ui: &mut Ui, cx: &mut PageCtx) {
        let logo = self
            .logo
            .get_or_insert_with(|| {
                let image = ColorImage::from_rgba_unmultiplied([64, 64], &crate::icon::render(64));
                ui.ctx().load_texture("shanya-logo", image, TextureOptions::LINEAR)
            })
            .id();

        if widgets::is_wide(ui) {
            ui.columns(2, |columns| {
                let [left, right] = columns else { return };
                counting(left, cx);
                left.add_space(theme::GAP);
                self.window(left, cx);
                left.add_space(theme::GAP);
                self.ignored(left, cx);
                discord_section(right, cx, logo);
                right.add_space(theme::GAP);
                data(right, cx);
                right.add_space(theme::GAP);
                about(right);
            });
        } else {
            counting(ui, cx);
            ui.add_space(theme::GAP);
            discord_section(ui, cx, logo);
            ui.add_space(theme::GAP);
            self.window(ui, cx);
            ui.add_space(theme::GAP);
            self.ignored(ui, cx);
            ui.add_space(theme::GAP);
            data(ui, cx);
            ui.add_space(theme::GAP);
            about(ui);
        }
    }

    fn ignored(&mut self, ui: &mut Ui, cx: &mut PageCtx) {
        let text = t();
        card(ui, |ui| {
            widgets::section_header(ui, Glyph::EyeOff, text.ignored, |_| {});
            widgets::hint(ui, text.ignored_hint);
            ui.add_space(6.0);

            let mut removed = None;
            ui.horizontal_wrapped(|ui| {
                if cx.settings.ignored_apps.is_empty() {
                    widgets::hint(ui, text.empty_list);
                }
                for exe in &cx.settings.ignored_apps {
                    if chip(ui, exe) {
                        removed = Some(exe.clone());
                    }
                }
            });
            if let Some(exe) = removed {
                cx.settings.set_ignored(&exe, false);
            }

            ui.add_space(10.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(text.find_to_ignore)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);

            let known = cx.data.summary(cx.live, cx.settings, Period::All);
            let query = self.search.trim().to_lowercase();
            let ctx = ui.ctx().clone();
            for app in known
                .apps
                .iter()
                .filter(|a| query.is_empty() || a.name.to_lowercase().contains(&query) || a.exe.contains(&query))
                .take(SUGGESTIONS)
            {
                let row = ListRow {
                    title: &app.name,
                    subtitle: &app.exe,
                    value: format::duration(app.seconds),
                    secondary: text.exclude.to_owned(),
                    secondary_color: theme::ACCENT,
                    fraction: None,
                    visual: cx.visuals.get(&ctx, &app.path, &app.name),
                    selected: false,
                };
                if widgets::list_row(ui, row).clicked() {
                    cx.settings.set_ignored(&app.exe, true);
                }
            }
        });
    }

    fn window(&mut self, ui: &mut Ui, cx: &mut PageCtx) {
        let text = t();
        card(ui, |ui| {
            widgets::section_header(ui, Glyph::Window, text.window, |_| {});
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                glyphs::paint(ui.painter(), icon, Glyph::Translate, theme::ACCENT);
                ui.label(RichText::new(text.language).font(theme::regular(13.5)));
                ui.add_space(8.0);
                widgets::segmented(ui, &mut cx.settings.language, &[(Lang::Ru, "Русский"), (Lang::En, "English")]);
            });
            ui.add_space(6.0);
            let autostart = self.autostart.get_or_insert_with(win::autostart::is_enabled);
            if ui.checkbox(autostart, text.autostart).changed()
                && let Err(err) = win::autostart::set_enabled(*autostart)
            {
                *autostart = !*autostart;
                cx.commands.push(Command::Notify(i18n::fill(text.failed, &[("error", &err.to_string())])));
            }
            ui.checkbox(&mut cx.settings.always_on_top, text.on_top);
            ui.checkbox(&mut cx.settings.monitor_self, text.monitor_self);
        });
    }
}

fn counting(ui: &mut Ui, cx: &mut PageCtx) {
    let text = t();
    card(ui, |ui| {
        widgets::section_header(ui, Glyph::Clock, text.counting, |_| {});
        ui.add_space(6.0);
        widgets::segmented(
            ui,
            &mut cx.settings.count_mode,
            &[(CountMode::Focus, text.count_focus), (CountMode::Running, text.count_running)],
        );
        widgets::hint(
            ui,
            match cx.settings.count_mode {
                CountMode::Focus => text.count_focus_hint,
                CountMode::Running => text.count_running_hint,
            },
        );
        ui.add_space(10.0);

        ui.label(RichText::new(text.idle_pause).font(theme::regular(13.5)));
        let mut idle_minutes = cx.settings.idle_timeout_secs / 60;
        ui.add(Slider::new(&mut idle_minutes, 0..=30).suffix(text.minutes_suffix));
        cx.settings.idle_timeout_secs = idle_minutes * 60;
        widgets::hint(ui, text.idle_hint);
        ui.add_space(8.0);

        ui.label(RichText::new(text.autosave).font(theme::regular(13.5)));
        ui.add(Slider::new(&mut cx.settings.autosave_secs, 10..=300).suffix(text.seconds_suffix));
    });
}

fn discord_section(ui: &mut Ui, cx: &mut PageCtx, logo: TextureId) {
    let text = t();
    card(ui, |ui| {
        widgets::section_header(ui, Glyph::Discord, "DISCORD", |_| {});
        ui.add_space(4.0);
        ui.checkbox(&mut cx.settings.discord_presence, text.discord_show);
        widgets::hint(ui, text.discord_hint);
        ui.add_space(8.0);
        ui.add_enabled_ui(cx.settings.discord_presence, |ui| discord_preview(ui, cx, logo));
        ui.add_space(8.0);
        if widgets::button(ui, Some(Glyph::Star), text.star, true).clicked() {
            win::shell::open(discord::REPOSITORY);
        }
    });
}

fn data(ui: &mut Ui, cx: &mut PageCtx) {
    let text = t();
    card(ui, |ui| {
        widgets::section_header(ui, Glyph::Archive, text.data, |_| {});
        ui.add_space(4.0);
        widgets::hint(ui, &cx.storage.root().display().to_string());
        ui.add_space(6.0);
        let actions = [
            (Glyph::Save, text.save, Some(Command::SaveNow)),
            (Glyph::Archive, text.backup, Some(Command::Backup)),
            (Glyph::Csv, text.export_csv, Some(Command::ExportCsv)),
            (Glyph::Folder, text.open_folder, None),
        ];
        for (glyph, label, command) in actions {
            if widgets::button(ui, Some(glyph), label, true).clicked() {
                match command {
                    Some(command) => cx.commands.push(command),
                    None => win::shell::open(&cx.storage.root().to_string_lossy()),
                }
            }
        }
        if let Some(saved) = cx.live.last_saved {
            widgets::hint(ui, &i18n::fill(text.saved_at, &[("time", &saved.format("%H:%M:%S").to_string())]));
        }
        if let Some(notice) = &cx.live.notice {
            widgets::hint(ui, notice);
        }
    });
}

fn about(ui: &mut Ui) {
    let text = t();
    card(ui, |ui| {
        widgets::section_header(ui, Glyph::Info, text.about, |_| {});
        ui.add_space(4.0);
        ui.label(RichText::new(format!("shanyaActivity {}", env!("CARGO_PKG_VERSION"))).font(theme::semibold(14.0)));
        widgets::hint(ui, text.privacy);
        widgets::hint(ui, text.shortcuts);
        if widgets::link(ui, "github.com/shzanya/Win-Activity-Tracker").clicked() {
            win::shell::open(discord::REPOSITORY);
        }
    });
}

fn discord_preview(ui: &mut Ui, cx: &mut PageCtx, logo: TextureId) {
    let text = t();
    let status = cx.live.discord.clone();
    let presence = status.as_ref().map_or_else(|| discord::compose(cx.live, None), |s| s.presence.clone());
    let offline = status.as_ref().is_some_and(|s| !s.connected);
    let shows_app = presence.detected || matches!(presence.image, PresenceImage::Url(_));
    let app_visual =
        cx.live.current_app.as_ref().filter(|_| shows_app).map(|app| cx.visuals.get(ui.ctx(), &app.path, &app.name));

    let height = 140.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12, DISCORD_CARD);
    let inner = rect.shrink(12.0);
    painter.text(inner.left_top(), Align2::LEFT_TOP, text.preview_playing, theme::semibold(10.5), theme::TEXT_DIM);

    let image = Rect::from_min_size(pos2(inner.left(), inner.top() + 20.0), vec2(60.0, 60.0));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    match app_visual.and_then(|v| v.icon) {
        Some(icon) => {
            painter.rect_filled(image, 12, theme::CARD_RAISED);
            painter.image(icon, image.shrink(9.0), uv, Color32::WHITE);
        }
        None => {
            painter.image(logo, image, uv, Color32::WHITE);
        }
    }

    let elapsed = (chrono::Local::now().timestamp() - presence.started).max(0);
    let clock = format!("{}:{:02}:{:02}", elapsed / 3600, elapsed / 60 % 60, elapsed % 60);
    let x = image.right() + 12.0;
    let width = inner.right() - x;
    let lines = [
        (presence.title.as_str(), theme::semibold(13.5), theme::TEXT),
        (presence.details.as_str(), theme::regular(12.0), theme::TEXT_DIM),
        (presence.state.as_str(), theme::regular(12.0), theme::TEXT_DIM),
        (clock.as_str(), theme::semibold(11.5), DISCORD_GREEN),
    ];
    for (i, (line, font, color)) in lines.into_iter().enumerate() {
        let pos = pos2(x, image.top() + i as f32 * 16.0);
        widgets::fitted_text(painter, pos, Align2::LEFT_TOP, line, font, color, width);
    }

    let button = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 30.0), inner.right_bottom());
    painter.rect_filled(button, 6, DISCORD_BUTTON);
    painter.text(button.center(), Align2::CENTER_CENTER, text.github_button, theme::semibold(12.5), theme::TEXT);
    if offline {
        widgets::hint(ui, text.discord_offline);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
}

fn chip(ui: &mut Ui, label: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), theme::regular(12.0), theme::TEXT);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 38.0, 28.0), Sense::click());
    let fill = if response.hovered() { theme::HOVER } else { theme::CARD_RAISED };
    ui.painter().rect_filled(rect, CornerRadius::same(255), fill);
    ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, theme::TEXT);
    let cross = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(9.0, 9.0));
    let color = if response.hovered() { theme::DISK } else { theme::TEXT_FAINT };
    glyphs::paint(ui.painter(), cross, Glyph::Close, color);
    response.on_hover_text(t().track_again).clicked()
}
