use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::model::CountMode;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Lang,
    pub count_mode: CountMode,
    pub idle_timeout_secs: u64,
    pub autosave_secs: u64,
    pub ignored_apps: Vec<String>,
    pub always_on_top: bool,
    pub expanded: bool,
    pub monitor_self: bool,
    pub discord_presence: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Lang::system(),
            count_mode: CountMode::Focus,
            idle_timeout_secs: 300,
            autosave_secs: 30,
            ignored_apps: vec!["screenclippinghost.exe".into()],
            always_on_top: false,
            expanded: false,
            monitor_self: false,
            discord_presence: true,
        }
    }
}

impl Settings {
    pub fn is_ignored(&self, exe: &str) -> bool {
        self.ignored_apps.iter().any(|ignored| ignored.eq_ignore_ascii_case(exe))
    }

    pub fn set_ignored(&mut self, exe: &str, ignored: bool) {
        self.ignored_apps.retain(|e| !e.eq_ignore_ascii_case(exe));
        if ignored {
            self.ignored_apps.push(exe.to_lowercase());
            self.ignored_apps.sort_unstable();
        }
    }
}
