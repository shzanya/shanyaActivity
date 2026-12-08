use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, TimeZone, Timelike};

use crate::i18n::{self, t};
use crate::model::{AppIdentity, CountMode, DayRecord};
use crate::settings::Settings;
use crate::storage::Storage;
use crate::win;
use crate::win::processes;

const TICK: Duration = Duration::from_secs(1);
const MAX_GAP: Duration = Duration::from_secs(3);
const LOCK_SCREEN: &str = "lockapp.exe";

pub type SharedLive = Arc<Mutex<Live>>;

pub fn own_exe_name() -> &'static str {
    static NAME: LazyLock<String> =
        LazyLock::new(|| std::env::current_exe().map(|path| file_name(&path).to_lowercase()).unwrap_or_default());
    &NAME
}

#[derive(Clone, Debug)]
pub struct RunningApp {
    pub app: AppIdentity,
    pub started: Option<DateTime<Local>>,
    pub focused: bool,
}

#[derive(Clone)]
pub struct Live {
    pub today: DayRecord,
    pub current_app: Option<AppIdentity>,
    pub running: Vec<RunningApp>,
    pub idle: bool,
    pub settings: Settings,
    pub launched: DateTime<Local>,
    pub last_saved: Option<DateTime<Local>>,
    pub notice: Option<String>,
    pub discord: Option<crate::discord::DiscordStatus>,
    pub revision: u64,
}

pub enum Command {
    SaveNow,
    Backup,
    ExportCsv,
    UpdateSettings(Settings),
    Notify(String),
}

pub struct Tracker {
    live: SharedLive,
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl Tracker {
    pub fn spawn(storage: Storage) -> Self {
        let today = Local::now().date_naive();
        let live = Arc::new(Mutex::new(Live {
            today: storage.load_day(today).unwrap_or_else(|| DayRecord::new(today)),
            current_app: None,
            running: Vec::new(),
            idle: false,
            settings: storage.load_settings(),
            launched: Local::now(),
            last_saved: None,
            notice: None,
            discord: None,
            revision: 0,
        }));

        let (tx, rx) = mpsc::channel();
        let shared = Arc::clone(&live);
        let thread = std::thread::Builder::new()
            .name("tracker".into())
            .spawn(move || {
                win::make_current_thread_background();
                let mut worker = Worker::new(storage, shared);
                let mut next_tick = Instant::now();
                loop {
                    match rx.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
                        Ok(command) => worker.handle(command),
                        Err(RecvTimeoutError::Timeout) => {
                            worker.tick();
                            next_tick += TICK;
                            if next_tick < Instant::now() {
                                next_tick = Instant::now() + TICK;
                            }
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                worker.save();
            })
            .expect("failed to start tracker thread");

        Self { live, commands: Some(tx), thread: Some(thread) }
    }

    pub fn live(&self) -> MutexGuard<'_, Live> {
        lock(&self.live)
    }

    pub fn shared(&self) -> SharedLive {
        Arc::clone(&self.live)
    }

    pub fn send(&self, command: Command) {
        if let Some(tx) = &self.commands {
            let _ = tx.send(command);
        }
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn lock(live: &Mutex<Live>) -> MutexGuard<'_, Live> {
    live.lock().unwrap_or_else(PoisonError::into_inner)
}

type ProcessEntry = Option<(AppIdentity, Option<DateTime<Local>>)>;

struct Worker {
    storage: Storage,
    live: SharedLive,
    identities: HashMap<String, AppIdentity>,
    processes: HashMap<u32, ProcessEntry>,
    last_tick: Instant,
    carry: Duration,
    dirty: bool,
    last_save: Instant,
}

impl Worker {
    fn new(storage: Storage, live: SharedLive) -> Self {
        Self {
            storage,
            live,
            identities: HashMap::new(),
            processes: HashMap::new(),
            last_tick: Instant::now(),
            carry: Duration::ZERO,
            dirty: false,
            last_save: Instant::now(),
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let elapsed = now - self.last_tick;
        self.last_tick = now;
        if elapsed <= MAX_GAP {
            self.carry += elapsed;
        }
        let seconds = self.carry.as_secs();
        self.carry -= Duration::from_secs(seconds);

        let settings = lock(&self.live).settings.clone();
        let foreground = win::foreground::foreground_process_path().map(|path| self.identify(&path));
        let locked = foreground.as_ref().is_some_and(|app| app.exe == LOCK_SCREEN);
        let idle = settings.idle_timeout_secs > 0 && win::foreground::idle_seconds() >= settings.idle_timeout_secs;
        let focused = foreground.filter(|_| !locked && !idle);
        let counted = |app: &AppIdentity| !settings.is_ignored(&app.exe) && app.exe != own_exe_name();
        let counted_focus = focused.clone().filter(counted);
        let running = self.running_apps(counted_focus.as_ref().map(|app| app.exe.as_str()));

        let clock = Local::now();
        self.roll_over_if_new_day(clock);

        let mut live = lock(&self.live);
        if seconds > 0 {
            let hour = clock.hour() as usize;
            if focused.is_some() {
                live.today.add_screen(seconds);
            }
            if let Some(app) = &counted_focus {
                live.today.add(app, CountMode::Focus, hour, seconds);
            }
            if settings.count_mode == CountMode::Running && !locked {
                for entry in running.iter().filter(|r| counted(&r.app)) {
                    live.today.add(&entry.app, CountMode::Running, hour, seconds);
                }
            }
            live.revision += 1;
            self.dirty = true;
        }
        live.current_app = counted_focus;
        live.running = running;
        live.idle = idle;
        let autosave = Duration::from_secs(live.settings.autosave_secs.max(5));
        drop(live);

        if self.dirty && self.last_save.elapsed() >= autosave {
            self.save();
        }
    }

    fn running_apps(&mut self, focused: Option<&str>) -> Vec<RunningApp> {
        let pids = win::foreground::windowed_pids();
        self.processes.retain(|pid, _| pids.binary_search(pid).is_ok());

        let mut apps: BTreeMap<String, RunningApp> = BTreeMap::new();
        for pid in pids {
            let entry = match self.processes.get(&pid) {
                Some(entry) => entry.clone(),
                None => {
                    let entry = self.describe(pid);
                    self.processes.insert(pid, entry.clone());
                    entry
                }
            };
            let Some((app, started)) = entry else { continue };
            if app.exe == own_exe_name() || app.exe == LOCK_SCREEN {
                continue;
            }
            apps.entry(app.exe.clone())
                .and_modify(|existing| existing.started = earliest(existing.started, started))
                .or_insert(RunningApp { focused: focused == Some(app.exe.as_str()), app, started });
        }

        let mut running: Vec<RunningApp> = apps.into_values().collect();
        running.sort_by_key(|r| r.started);
        running
    }

    fn describe(&mut self, pid: u32) -> ProcessEntry {
        let process = processes::open(pid)?;
        let path = processes::image_path(&process)?;
        let started = processes::started_unix(&process).and_then(|secs| Local.timestamp_opt(secs, 0).single());
        Some((self.identify(&path), started))
    }

    fn roll_over_if_new_day(&mut self, clock: DateTime<Local>) {
        let date = clock.date_naive();
        if lock(&self.live).today.date == date {
            return;
        }
        self.save();
        let fresh = self.storage.load_day(date).unwrap_or_else(|| DayRecord::new(date));
        let mut live = lock(&self.live);
        live.today = fresh;
        live.revision += 1;
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::SaveNow => {
                self.save();
                self.notify(t().saved.to_owned());
            }
            Command::Backup => {
                self.save();
                let result = self.storage.create_backup();
                self.report_file(t().backup_done, result);
            }
            Command::ExportCsv => {
                self.save();
                let result = self.storage.export_csv();
                self.report_file(t().export_done, result);
            }
            Command::UpdateSettings(settings) => {
                if let Err(err) = self.storage.save_settings(&settings) {
                    self.notify(failure(&err));
                }
                let mut live = lock(&self.live);
                live.settings = settings;
                live.revision += 1;
            }
            Command::Notify(notice) => self.notify(notice),
        }
    }

    fn save(&mut self) {
        let today = lock(&self.live).today.clone();
        let result = self.storage.save_day(&today);
        self.last_save = Instant::now();
        let mut live = lock(&self.live);
        match result {
            Ok(()) => {
                self.dirty = false;
                live.last_saved = Some(Local::now());
            }
            Err(err) => live.notice = Some(failure(&err)),
        }
    }

    fn report_file(&self, template: &str, result: std::io::Result<std::path::PathBuf>) {
        let notice = match result {
            Ok(path) => i18n::fill(template, &[("file", &file_name(&path))]),
            Err(err) => failure(&err),
        };
        self.notify(notice);
    }

    fn notify(&self, notice: String) {
        lock(&self.live).notice = Some(notice);
    }

    fn identify(&mut self, path: &str) -> AppIdentity {
        self.identities
            .entry(path.to_owned())
            .or_insert_with(|| AppIdentity {
                exe: file_name(Path::new(path)).to_lowercase(),
                name: win::appinfo::display_name(path),
                path: path.to_owned(),
            })
            .clone()
    }
}

fn earliest(a: Option<DateTime<Local>>, b: Option<DateTime<Local>>) -> Option<DateTime<Local>> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

fn failure(error: &std::io::Error) -> String {
    i18n::fill(t().failed, &[("error", &error.to_string())])
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
