use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::model::DayRecord;
use crate::settings::Settings;

const APP_DIR: &str = "shanyaActivity";
const LEGACY_DIR: &str = "WinActivityTracker";
const BACKUP_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct Storage {
    root: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Backup {
    version: u32,
    created: NaiveDateTime,
    settings: Settings,
    days: Vec<DayRecord>,
}

impl Storage {
    pub fn open() -> io::Result<Self> {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "%APPDATA% is not set"))?;
        let root = base.join(APP_DIR);
        let legacy = base.join(LEGACY_DIR);
        if !root.exists() && legacy.exists() {
            let _ = fs::rename(&legacy, &root);
        }
        Self::at(root)
    }

    pub fn at(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(root.join("days"))?;
        fs::create_dir_all(root.join("backups"))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn load_settings(&self) -> Settings {
        read_json(&self.root.join("settings.json")).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        write_json(&self.root.join("settings.json"), settings)
    }

    fn day_path(&self, date: NaiveDate) -> PathBuf {
        self.root
            .join("days")
            .join(format!("{:04}", date.year()))
            .join(format!("{:02}", date.month()))
            .join(format!("{date}.json"))
    }

    pub fn load_day(&self, date: NaiveDate) -> Option<DayRecord> {
        read_json(&self.day_path(date))
    }

    pub fn save_day(&self, day: &DayRecord) -> io::Result<()> {
        write_json(&self.day_path(day.date), day)
    }

    pub fn load_all_days(&self) -> Vec<DayRecord> {
        let mut days: Vec<DayRecord> =
            json_files_under(&self.root.join("days")).iter().filter_map(|path| read_json(path)).collect();
        days.sort_unstable_by_key(|d| d.date);
        days
    }

    pub fn create_backup(&self) -> io::Result<PathBuf> {
        let created = Local::now().naive_local();
        let backup =
            Backup { version: BACKUP_VERSION, created, settings: self.load_settings(), days: self.load_all_days() };
        let path = self.backups_dir().join(format!("backup-{}.json", created.format("%Y-%m-%d_%H-%M-%S")));
        write_json(&path, &backup)?;
        Ok(path)
    }

    pub fn export_csv(&self) -> io::Result<PathBuf> {
        let created = Local::now().naive_local();
        let mut csv = String::from("date,exe,name,focus_seconds,running_seconds\n");
        for day in self.load_all_days() {
            for (exe, usage) in &day.apps {
                let name = csv_field(&usage.name);
                let exe = csv_field(exe);
                csv.push_str(&format!("{},{exe},{name},{},{}\n", day.date, usage.seconds, usage.running_seconds));
            }
        }
        let path = self.backups_dir().join(format!("export-{}.csv", created.format("%Y-%m-%d_%H-%M-%S")));
        fs::write(&path, csv)?;
        Ok(path)
    }
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n']) { format!("\"{}\"", value.replace('"', "\"\"")) } else { value.to_owned() }
}

fn json_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "json") {
                files.push(path);
            }
        }
    }
    files
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(value) => Some(value),
        Err(err) => {
            eprintln!("{}: {err}", path.display());
            let _ = fs::rename(path, path.with_extension("json.corrupt"));
            None
        }
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppIdentity, CountMode};

    #[test]
    fn day_roundtrip_and_backup() {
        let root = std::env::temp_dir().join(format!("wat-test-{}", std::process::id()));
        let storage = Storage::at(root.clone()).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();

        let mut day = DayRecord::new(date);
        let app = AppIdentity { exe: "code.exe".into(), name: "Code".into(), path: String::new() };
        day.add(&app, CountMode::Focus, 9, 42);
        storage.save_day(&day).unwrap();

        assert!(root.join("days/2026/12/2026-12-08.json").exists());
        let loaded = storage.load_day(date).unwrap();
        assert_eq!(loaded.apps["code.exe"].seconds, 42);
        assert_eq!(storage.load_all_days().len(), 1);
        assert!(storage.create_backup().unwrap().exists());
        let csv = fs::read_to_string(storage.export_csv().unwrap()).unwrap();
        assert!(csv.contains("2026-12-08,code.exe,Code,42,0"));

        fs::remove_dir_all(root).unwrap();
    }
}
