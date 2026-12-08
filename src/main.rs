#![windows_subsystem = "windows"]

mod app;
mod apps;
mod detectable;
mod discord;
mod format;
mod history;
mod i18n;
mod icon;
mod model;
mod monitor;
mod settings;
mod stats;
mod storage;
mod tracker;
mod ui;
mod win;

use eframe::egui;
use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{Backends, PowerPreference};

use crate::app::{Launch, ShanyaApp};
use crate::storage::Storage;
use crate::tracker::Tracker;

const APP_NAME: &str = "shanyaActivity";

fn main() -> eframe::Result {
    let Some(_instance) = win::instance::acquire(APP_NAME, APP_NAME) else {
        return Ok(());
    };
    let storage = Storage::open().expect("cannot create the data folder in %APPDATA%");
    let launch = Launch::from_args(std::env::args());
    let tracker = Tracker::spawn(storage.clone());
    let expanded = tracker.live().settings.expanded;

    eframe::run_native(
        APP_NAME,
        native_options(expanded),
        Box::new(move |cc| Ok(Box::new(ShanyaApp::new(cc, tracker, storage, launch)))),
    )
}

fn native_options(expanded: bool) -> eframe::NativeOptions {
    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id(APP_NAME)
        .with_inner_size(app::window_size(expanded))
        .with_min_inner_size([400.0, 560.0])
        .with_max_inner_size([8000.0, 8000.0])
        .with_decorations(false)
        .with_icon(ui::theme::window_icon());

    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.power_preference = PowerPreference::LowPower;
    setup.instance_descriptor.backends = Backends::DX12;

    let mut options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    options.wgpu_options.wgpu_setup = WgpuSetup::CreateNew(setup);
    options
}
