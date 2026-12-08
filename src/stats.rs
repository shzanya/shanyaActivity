use std::collections::HashMap;

use chrono::{Duration, NaiveDate};

use crate::i18n::t;
use crate::model::{CountMode, DayRecord, HOURS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Period {
    #[default]
    Today,
    Week,
    Month,
    All,
}

impl Period {
    pub const ALL: [Period; 4] = [Period::Today, Period::Week, Period::Month, Period::All];

    pub fn label(self) -> &'static str {
        match self {
            Period::Today => t().day,
            Period::Week => t().week,
            Period::Month => t().month,
            Period::All => t().all,
        }
    }

    pub fn contains(self, day: NaiveDate, today: NaiveDate) -> bool {
        let within = |days: i64| day <= today && (today - day).num_days() < days;
        match self {
            Period::Today => day == today,
            Period::Week => within(7),
            Period::Month => within(30),
            Period::All => true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppTotal {
    pub exe: String,
    pub name: String,
    pub path: String,
    pub seconds: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub screen_seconds: u64,
    pub app_seconds: u64,
    pub apps: Vec<AppTotal>,
    pub hourly: [u64; HOURS],
    pub days: usize,
}

impl Summary {
    pub fn from_days<'a>(
        days: impl IntoIterator<Item = &'a DayRecord>,
        mode: CountMode,
        hidden: impl Fn(&str) -> bool,
    ) -> Self {
        let mut summary = Summary::default();
        let mut totals: HashMap<&str, AppTotal> = HashMap::new();

        for day in days {
            summary.days += 1;
            summary.screen_seconds += day.screen_seconds;
            for (exe, usage) in day.apps.iter().filter(|(exe, u)| !hidden(exe) && u.total(mode) > 0) {
                let seconds = usage.total(mode);
                summary.app_seconds += seconds;
                for (slot, secs) in summary.hourly.iter_mut().zip(usage.hours(mode)) {
                    *slot += u64::from(*secs);
                }
                totals.entry(exe).and_modify(|t| t.seconds += seconds).or_insert_with(|| AppTotal {
                    exe: exe.clone(),
                    name: usage.name.clone(),
                    path: usage.path.clone(),
                    seconds,
                });
            }
        }

        summary.apps = totals.into_values().collect();
        summary.apps.sort_unstable_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.name.cmp(&b.name)));
        summary
    }

    pub fn share(&self, seconds: u64) -> f32 {
        if self.app_seconds == 0 { 0.0 } else { seconds as f32 * 100.0 / self.app_seconds as f32 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AppDetail {
    pub seconds: u64,
    pub active_days: usize,
    pub hourly: [u64; HOURS],
}

impl AppDetail {
    pub fn compute(days: &[&DayRecord], exe: &str, mode: CountMode) -> Self {
        let mut detail = AppDetail::default();
        for usage in days.iter().filter_map(|d| d.apps.get(exe)).filter(|u| u.total(mode) > 0) {
            detail.seconds += usage.total(mode);
            detail.active_days += 1;
            for (slot, secs) in detail.hourly.iter_mut().zip(usage.hours(mode)) {
                *slot += u64::from(*secs);
            }
        }
        detail
    }

    pub fn average_per_active_day(&self) -> u64 {
        self.seconds.checked_div(self.active_days as u64).unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
pub struct DayTotal {
    pub date: NaiveDate,
    pub screen_seconds: u64,
    pub top_apps: Vec<AppTotal>,
}

pub fn last_days(
    days: &[&DayRecord],
    today: NaiveDate,
    count: i64,
    mode: CountMode,
    hidden: impl Fn(&str) -> bool,
) -> Vec<DayTotal> {
    let by_date: HashMap<NaiveDate, &DayRecord> = days.iter().map(|d| (d.date, *d)).collect();
    (0..count)
        .rev()
        .map(|back| {
            let date = today - Duration::days(back);
            let summary = by_date.get(&date).map(|d| Summary::from_days([*d], mode, &hidden)).unwrap_or_default();
            DayTotal {
                date,
                screen_seconds: summary.screen_seconds,
                top_apps: summary.apps.into_iter().take(3).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppIdentity;

    fn app(exe: &str) -> AppIdentity {
        AppIdentity { exe: exe.into(), name: exe.into(), path: String::new() }
    }

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn sample_days() -> (DayRecord, DayRecord) {
        let mut a = DayRecord::new(date(7));
        a.add(&app("code.exe"), CountMode::Focus, 10, 60);
        a.add(&app("chrome.exe"), CountMode::Focus, 10, 30);
        a.add(&app("steam.exe"), CountMode::Running, 10, 500);
        let mut b = DayRecord::new(date(8));
        b.add(&app("chrome.exe"), CountMode::Focus, 11, 90);
        (a, b)
    }

    #[test]
    fn summary_merges_days_sorts_and_hides() {
        let (a, b) = sample_days();
        let s = Summary::from_days([&a, &b], CountMode::Focus, |_| false);
        assert_eq!(s.days, 2);
        assert_eq!(s.app_seconds, 180);
        assert_eq!(s.apps.len(), 2);
        assert_eq!(s.apps[0].exe, "chrome.exe");
        assert_eq!(s.hourly[10], 90);
        assert!((s.share(90) - 50.0).abs() < f32::EPSILON);

        let hidden = Summary::from_days([&a, &b], CountMode::Focus, |exe| exe == "chrome.exe");
        assert_eq!(hidden.app_seconds, 60);

        let running = Summary::from_days([&a, &b], CountMode::Running, |_| false);
        assert_eq!(running.apps.len(), 1);
        assert_eq!(running.apps[0].exe, "steam.exe");
    }

    #[test]
    fn app_detail_and_daily_totals() {
        let (a, b) = sample_days();
        let detail = AppDetail::compute(&[&a, &b], "chrome.exe", CountMode::Focus);
        assert_eq!(detail.seconds, 120);
        assert_eq!(detail.active_days, 2);
        assert_eq!(detail.average_per_active_day(), 60);

        let totals = last_days(&[&a, &b], date(8), 3, CountMode::Focus, |_| false);
        assert_eq!(totals.len(), 3);
        assert_eq!(totals[0].date, date(6));
        assert!(totals[0].top_apps.is_empty());
        assert_eq!(totals[2].top_apps[0].exe, "chrome.exe");
    }

    #[test]
    fn periods_are_inclusive_windows() {
        let today = date(8);
        assert!(Period::Week.contains(today, today));
        assert!(Period::Week.contains(date(2), today));
        assert!(!Period::Week.contains(date(1), today));
        assert!(Period::Month.contains(date(1), today));
    }
}
