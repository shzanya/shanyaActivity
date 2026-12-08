pub mod monitor;
pub mod settings;
pub mod time;

use std::rc::Rc;

use chrono::NaiveDate;
use eframe::egui::Ui;

use super::app_visuals::AppVisuals;
use super::dataset::Dataset;
use super::widgets;
use crate::i18n::{self, t};
use crate::settings::Settings;
use crate::stats::{Period, Summary};
use crate::storage::Storage;
use crate::tracker::{Command, Live};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Time,
    Monitor,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProcessSort {
    #[default]
    Cpu,
    Gpu,
    Memory,
}

#[derive(Clone, Debug)]
pub struct KillRequest {
    pub name: String,
    pub instances: Vec<(u32, u64)>,
}

#[derive(Default)]
pub struct ViewState {
    pub mode: Mode,
    pub settings_open: bool,
    pub period: Period,
    pub open_app: Option<String>,
    pub pinned_day: Option<NaiveDate>,
    pub running_pinned: bool,
    pub show_all: bool,
    pub process_sort: ProcessSort,
    pub drives_open: bool,
    pub pending_kill: Option<KillRequest>,
}

pub struct PageCtx<'a> {
    pub live: &'a Live,
    pub data: &'a mut Dataset,
    pub visuals: &'a mut AppVisuals,
    pub settings: &'a mut Settings,
    pub view: &'a mut ViewState,
    pub storage: &'a Storage,
    pub commands: &'a mut Vec<Command>,
}

impl PageCtx<'_> {
    pub fn summary(&mut self) -> Rc<Summary> {
        self.data.summary(self.live, self.settings, self.view.period)
    }

    pub fn ignore_app(&mut self, exe: &str) {
        self.settings.set_ignored(exe, true);
        if self.view.open_app.as_deref() == Some(exe) {
            self.view.open_app = None;
        }
    }
}

pub fn period_switch(ui: &mut Ui, period: &mut Period) {
    let options = Period::ALL.map(|p| (p, p.label()));
    widgets::segmented(ui, period, &options);
}

pub fn show_more(ui: &mut Ui, expanded: &mut bool, hidden: usize) {
    if hidden == 0 && !*expanded {
        return;
    }
    ui.add_space(4.0);
    let label =
        if *expanded { t().collapse.to_owned() } else { i18n::fill(t().show_more, &[("n", &hidden.to_string())]) };
    if widgets::link(ui, &label).clicked() {
        *expanded = !*expanded;
    }
}
