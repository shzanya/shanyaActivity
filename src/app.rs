use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Id, Key, Modifiers, Rect, ResizeDirection, RichText, Sense, Ui, ViewportCommand,
    WindowLevel, pos2, vec2,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::discord::DiscordPresence;
use crate::i18n::{self, t};
use crate::monitor::Monitor;
use crate::settings::Settings;
use crate::storage::Storage;
use crate::tracker::{Command, Live, Tracker};
use crate::ui::app_visuals::AppVisuals;
use crate::ui::dataset::Dataset;
use crate::ui::pages::settings::SettingsPage;
use crate::ui::pages::{self, KillRequest, Mode, PageCtx, ViewState};
use crate::ui::titlebar::{self, TitleAction};
use crate::ui::{theme, widgets};
use crate::win;
use crate::win::processes;
use crate::win::tray::{Tray, TrayEvent};

const REFRESH: Duration = Duration::from_secs(1);
const TOAST_FOR: Duration = Duration::from_secs(4);
const RESIZE_EDGE: f32 = 5.0;
const HIDE_FRAMES: u8 = 2;
const COMPACT: [f32; 2] = [440.0, 840.0];
const EXPANDED: [f32; 2] = [1200.0, 840.0];
pub const PROCESSES_FLAG: &str = "--processes";

pub struct Launch {
    pub minimized: bool,
    pub mode: Mode,
}

impl Launch {
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let mut launch = Self { minimized: false, mode: Mode::Time };
        for arg in args {
            match arg.as_str() {
                win::autostart::MINIMIZED_FLAG => launch.minimized = true,
                PROCESSES_FLAG => launch.mode = Mode::Monitor,
                _ => {}
            }
        }
        launch
    }
}

pub fn window_size(expanded: bool) -> [f32; 2] {
    if expanded { EXPANDED } else { COMPACT }
}

pub struct ShanyaApp {
    tracker: Tracker,
    storage: Storage,
    monitor: Option<Monitor>,
    tray: Option<Tray>,
    tray_events: Receiver<TrayEvent>,
    _presence: Option<DiscordPresence>,
    data: Dataset,
    visuals: AppVisuals,
    view: ViewState,
    settings_page: SettingsPage,
    settings: Settings,
    sent_settings: Settings,
    window_level: Option<bool>,
    hidden: bool,
    hide_frames: u8,
    quitting: bool,
    seen_notice: Option<String>,
    toast: Option<(String, Instant)>,
}

impl ShanyaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, tracker: Tracker, storage: Storage, launch: Launch) -> Self {
        theme::install(&cc.egui_ctx);
        if let Ok(handle) = cc.window_handle()
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            let [r, g, b, _] = theme::BORDER.to_array();
            win::shell::style_frameless_window(handle.hwnd.get(), [r, g, b]);
        }
        let (settings, seen_notice) = {
            let live = tracker.live();
            (live.settings.clone(), live.notice.clone())
        };
        i18n::set(settings.language);

        let (sender, tray_events) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let tray = Tray::spawn(move |event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        });
        if launch.minimized && tray.is_none() {
            cc.egui_ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }

        Self {
            _presence: DiscordPresence::spawn(tracker.shared(), storage.root().join("detectable.json")),
            hidden: launch.minimized && tray.is_some(),
            hide_frames: if launch.minimized && tray.is_some() { HIDE_FRAMES } else { 0 },
            quitting: false,
            tracker,
            storage,
            monitor: None,
            tray,
            tray_events,
            data: Dataset::default(),
            visuals: AppVisuals::default(),
            view: ViewState { mode: launch.mode, ..ViewState::default() },
            settings_page: SettingsPage::default(),
            sent_settings: settings.clone(),
            settings,
            window_level: None,
            seen_notice,
            toast: None,
        }
    }

    fn finish_startup(&mut self, ctx: &egui::Context) {
        if self.hide_frames == 0 {
            return;
        }
        self.hide_frames -= 1;
        if self.hide_frames == 0 {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        } else {
            ctx.request_repaint();
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        self.hide_frames = 0;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn switch_mode(&mut self, mode: Mode) {
        self.view.mode = mode;
        self.view.settings_open = false;
        self.view.show_all = false;
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.hidden = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if requested && !self.quitting && self.tray.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.tray_events.try_recv() {
            match event {
                TrayEvent::Show => self.show_window(ctx),
                TrayEvent::Time => {
                    self.switch_mode(Mode::Time);
                    self.show_window(ctx);
                }
                TrayEvent::Processes => {
                    self.switch_mode(Mode::Monitor);
                    self.show_window(ctx);
                }
                TrayEvent::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn sync_monitor(&mut self, ctx: &egui::Context) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let wanted = !self.hidden && !minimized && self.view.mode == Mode::Monitor && !self.view.settings_open;
        if wanted && self.monitor.is_none() {
            self.monitor = Some(Monitor::start());
        } else if !wanted {
            self.monitor = None;
        }
    }

    fn handle_title(&mut self, ctx: &egui::Context, action: TitleAction) {
        match action {
            TitleAction::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
            TitleAction::ToggleExpanded => {
                self.settings.expanded = !self.settings.expanded;
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(window_size(self.settings.expanded).into()));
            }
            TitleAction::ToggleSettings => self.view.settings_open = !self.view.settings_open,
            TitleAction::SwitchMode(mode) => self.switch_mode(mode),
        }
        self.sync_monitor(ctx);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (time, processes, settings, back) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::CTRL, Key::Num1),
                i.consume_key(Modifiers::CTRL, Key::Num2),
                i.consume_key(Modifiers::CTRL, Key::Comma),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if time {
            self.switch_mode(Mode::Time);
        }
        if processes {
            self.switch_mode(Mode::Monitor);
        }
        if settings {
            self.view.settings_open = !self.view.settings_open;
        }
        if back {
            if self.view.pending_kill.is_some() {
                self.view.pending_kill = None;
            } else if self.view.settings_open {
                self.view.settings_open = false;
            } else {
                self.view.open_app = None;
            }
        }
    }

    fn content(&mut self, ui: &mut Ui, live: &Live, commands: &mut Vec<Command>) {
        let monitor = self.monitor.as_ref().map(Monitor::snapshot);
        let Self { data, visuals, view, settings, storage, settings_page, .. } = self;
        let salt = (view.mode, view.settings_open);
        egui::ScrollArea::vertical().id_salt(salt).auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 2, bottom: 16 }).show(ui, |ui| {
                let mut cx = PageCtx { live, data, visuals, settings, view, storage, commands };
                if cx.view.settings_open {
                    settings_page.show(ui, &mut cx);
                } else if cx.view.mode == Mode::Time {
                    pages::time::show(ui, &mut cx);
                } else if let Some(state) = &monitor {
                    pages::monitor::show(ui, &mut cx, state);
                }
            });
        });
    }

    fn kill_dialog(&mut self, ctx: &egui::Context, request: &KillRequest, commands: &mut Vec<Command>) {
        let text = t();
        let mut decision = None;
        let modal = egui::Modal::new(Id::NULL.with("end-task"))
            .frame(egui::Frame::new().fill(theme::CARD).corner_radius(theme::RADIUS).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(340.0);
                let title = i18n::fill(text.end_title, &[("name", &request.name)]);
                ui.label(RichText::new(title).font(theme::semibold(16.0)).color(theme::TEXT));
                ui.add_space(4.0);
                widgets::hint(ui, &i18n::fill(text.end_body, &[("n", &request.instances.len().to_string())]));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let end = egui::Button::new(
                        RichText::new(text.end_task).color(Color32::WHITE).font(theme::semibold(13.0)),
                    )
                    .fill(theme::CRIMSON)
                    .corner_radius(10)
                    .min_size(vec2(0.0, 34.0));
                    if ui.add(end).clicked() {
                        decision = Some(true);
                    }
                    if widgets::button(ui, None, text.cancel, false).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if modal.should_close() && decision.is_none() {
            decision = Some(false);
        }
        let Some(confirmed) = decision else { return };
        if confirmed {
            let failed =
                request.instances.iter().filter(|(pid, created)| !processes::terminate(*pid, *created)).count();
            if failed > 0 {
                commands.push(Command::Notify(i18n::fill(text.end_failed, &[("name", &request.name)])));
            }
        }
        self.view.pending_kill = None;
    }

    fn update_toast(&mut self, ctx: &egui::Context, live: &Live) {
        if live.notice != self.seen_notice {
            self.seen_notice.clone_from(&live.notice);
            self.toast = live.notice.clone().map(|notice| (notice, Instant::now()));
        }
        let Some((message, shown)) = &self.toast else { return };
        if shown.elapsed() > TOAST_FOR {
            self.toast = None;
            return;
        }
        egui::Area::new(Id::NULL.with("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::CARD_RAISED)
                    .stroke(egui::Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.5)))
                    .corner_radius(14)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| ui.label(RichText::new(message).font(theme::regular(13.0)).color(theme::TEXT)));
            });
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn apply_settings(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) {
        i18n::set(self.settings.language);
        if self.window_level != Some(self.settings.always_on_top) {
            let level = if self.settings.always_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            self.window_level = Some(self.settings.always_on_top);
        }
        let dragging = ctx.input(|i| i.pointer.any_down());
        if !dragging && self.settings != self.sent_settings {
            self.sent_settings = self.settings.clone();
            commands.push(Command::UpdateSettings(self.settings.clone()));
        }
    }
}

impl eframe::App for ShanyaApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray(ctx);
        self.handle_close_request(ctx);
        self.sync_monitor(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let window = ui.max_rect();
        let live = self.tracker.live().clone();
        self.data.sync(&self.storage, live.today.date);
        self.handle_shortcuts(&ctx);
        let mut commands = Vec::new();

        if let Some(action) = titlebar::show(ui, self.view.mode, self.view.settings_open) {
            self.handle_title(&ctx, action);
        }
        self.content(ui, &live, &mut commands);
        if let Some(request) = self.view.pending_kill.clone() {
            self.kill_dialog(&ctx, &request, &mut commands);
        }
        self.update_toast(&ctx, &live);
        self.apply_settings(&ctx, &mut commands);
        for command in commands {
            self.tracker.send(command);
        }
        resize_edges(ui, window);
        self.finish_startup(&ctx);
        ctx.request_repaint_after(REFRESH);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::BG.to_normalized_gamma_f32()
    }
}

fn resize_edges(ui: &mut Ui, window: Rect) {
    if ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let e = RESIZE_EDGE;
    let (l, r, t, b) = (window.left(), window.right(), window.top(), window.bottom());
    let zones = [
        (Rect::from_min_max(pos2(l, t + e), pos2(l + e, b - e)), ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(pos2(r - e, t + e), pos2(r, b - e)), ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(pos2(l + e, t), pos2(r - e, t + e)), ResizeDirection::North, CursorIcon::ResizeVertical),
        (Rect::from_min_max(pos2(l + e, b - e), pos2(r - e, b)), ResizeDirection::South, CursorIcon::ResizeVertical),
        (Rect::from_min_max(pos2(l, t), pos2(l + e, t + e)), ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (Rect::from_min_max(pos2(r - e, t), pos2(r, t + e)), ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (Rect::from_min_max(pos2(l, b - e), pos2(l + e, b)), ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (
            Rect::from_min_max(pos2(r - e * 2.0, b - e * 2.0), pos2(r, b)),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeNwSe,
        ),
    ];
    for (i, (rect, direction, cursor)) in zones.into_iter().enumerate() {
        let response = ui.interact(rect, ui.scope_id().with(("resize", i)), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if response.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
