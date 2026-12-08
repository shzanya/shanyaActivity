use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub const HOURS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountMode {
    #[default]
    Focus,
    Running,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppUsage {
    pub name: String,
    pub path: String,
    pub seconds: u64,
    pub hourly: [u32; HOURS],
    #[serde(default, skip_serializing_if = "is_zero")]
    pub running_seconds: u64,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub running_hourly: [u32; HOURS],
}

impl AppUsage {
    pub fn total(&self, mode: CountMode) -> u64 {
        match mode {
            CountMode::Focus => self.seconds,
            CountMode::Running => self.running_seconds,
        }
    }

    pub fn hours(&self, mode: CountMode) -> &[u32; HOURS] {
        match mode {
            CountMode::Focus => &self.hourly,
            CountMode::Running => &self.running_hourly,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayRecord {
    pub date: NaiveDate,
    pub screen_seconds: u64,
    pub apps: BTreeMap<String, AppUsage>,
}

impl DayRecord {
    pub fn new(date: NaiveDate) -> Self {
        Self { date, screen_seconds: 0, apps: BTreeMap::new() }
    }

    pub fn add_screen(&mut self, seconds: u64) {
        self.screen_seconds += seconds;
    }

    pub fn add(&mut self, app: &AppIdentity, mode: CountMode, hour: usize, seconds: u64) {
        let usage = self.apps.entry(app.exe.clone()).or_insert_with(|| AppUsage {
            name: app.name.clone(),
            path: app.path.clone(),
            ..AppUsage::default()
        });
        let (total, hourly) = match mode {
            CountMode::Focus => (&mut usage.seconds, &mut usage.hourly),
            CountMode::Running => (&mut usage.running_seconds, &mut usage.running_hourly),
        };
        *total += seconds;
        hourly[hour.min(HOURS - 1)] += seconds as u32;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppIdentity {
    pub exe: String,
    pub name: String,
    pub path: String,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

fn is_empty(hours: &[u32; HOURS]) -> bool {
    hours.iter().all(|h| *h == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_are_stored_separately_and_running_is_optional_on_disk() {
        let app = AppIdentity { exe: "code.exe".into(), name: "Code".into(), path: String::new() };
        let mut day = DayRecord::new(NaiveDate::from_ymd_opt(2026, 12, 8).unwrap());
        day.add(&app, CountMode::Focus, 9, 30);
        assert!(!serde_json::to_string(&day).unwrap().contains("running"));

        day.add(&app, CountMode::Running, 9, 90);
        let usage = &day.apps["code.exe"];
        assert_eq!(usage.total(CountMode::Focus), 30);
        assert_eq!(usage.total(CountMode::Running), 90);
        assert_eq!(usage.hours(CountMode::Running)[9], 90);

        let legacy = r#"{"date":"2026-12-08","screen_seconds":1,"apps":{"a.exe":{"name":"A","path":"","seconds":5,"hourly":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}}"#;
        let parsed: DayRecord = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.apps["a.exe"].running_seconds, 0);
    }
}
