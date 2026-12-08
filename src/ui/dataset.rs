use std::rc::Rc;

use chrono::NaiveDate;

use crate::model::{CountMode, DayRecord};
use crate::settings::Settings;
use crate::stats::{Period, Summary};
use crate::storage::Storage;
use crate::tracker::{Live, own_exe_name};

pub fn is_hidden(settings: &Settings, exe: &str) -> bool {
    exe == own_exe_name() || settings.is_ignored(exe)
}

#[derive(PartialEq)]
struct CacheKey {
    period: Period,
    mode: CountMode,
    revision: u64,
    today: NaiveDate,
    ignored: Vec<String>,
}

#[derive(Default)]
pub struct Dataset {
    past: Vec<DayRecord>,
    loaded_for: Option<NaiveDate>,
    cache: Option<(CacheKey, Rc<Summary>)>,
}

impl Dataset {
    pub fn sync(&mut self, storage: &Storage, today: NaiveDate) {
        if self.loaded_for == Some(today) {
            return;
        }
        self.past = storage.load_all_days().into_iter().filter(|d| d.date < today).collect();
        self.loaded_for = Some(today);
        self.cache = None;
    }

    pub fn days<'a>(&'a self, live: &'a Live, period: Period) -> Vec<&'a DayRecord> {
        let today = live.today.date;
        self.past.iter().filter(|d| period.contains(d.date, today)).chain([&live.today]).collect()
    }

    pub fn summary(&mut self, live: &Live, settings: &Settings, period: Period) -> Rc<Summary> {
        let key = CacheKey {
            period,
            mode: settings.count_mode,
            revision: live.revision,
            today: live.today.date,
            ignored: settings.ignored_apps.clone(),
        };
        if let Some((cached, summary)) = &self.cache
            && *cached == key
        {
            return Rc::clone(summary);
        }
        let hidden = |exe: &str| is_hidden(settings, exe);
        let summary = Rc::new(Summary::from_days(self.days(live, period), settings.count_mode, hidden));
        self.cache = Some((key, Rc::clone(&summary)));
        summary
    }
}
