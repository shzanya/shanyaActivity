use std::collections::HashMap;
use std::ops::Add;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::history::SystemHistory;
use crate::win;
use crate::win::drives::{self, Drive};
use crate::win::processes::{ProcessSample, ProcessSampler};
use crate::win::system::SystemSampler;

const INTERVAL: Duration = Duration::from_secs(1);
const DRIVES_EVERY: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default)]
pub struct ProcessGroup {
    pub exe: String,
    pub name: String,
    pub path: String,
    pub instances: Vec<(u32, u64)>,
    pub count: usize,
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    pub memory: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct MonitorState {
    pub system: SystemHistory,
    pub groups: Vec<ProcessGroup>,
    pub drives: Vec<Drive>,
    pub processes: usize,
}

pub struct Monitor {
    state: Arc<Mutex<MonitorState>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Monitor {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(MonitorState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, stopping) = (Arc::clone(&state), Arc::clone(&stop));
        let thread = std::thread::Builder::new()
            .name("monitor".into())
            .spawn(move || run(&shared, &stopping))
            .expect("failed to start monitor thread");
        Self { state, stop, thread: Some(thread) }
    }

    pub fn snapshot(&self) -> MonitorState {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(state: &Mutex<MonitorState>, stop: &AtomicBool) {
    win::make_current_thread_background();
    let mut system = SystemSampler::new();
    let mut processes = ProcessSampler::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut drive_list: Vec<Drive> = Vec::new();
    let mut drives_checked: Option<Instant> = None;

    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        if drives_checked.is_none_or(|at| at.elapsed() >= DRIVES_EVERY) {
            drive_list = drives::list();
            drives_checked = Some(started);
        }
        let measurement = system.sample();
        let samples = processes.sample();
        let count = samples.len();
        let gpu = measurement.system.gpu.is_some().then_some(&measurement.gpu_by_pid);
        let groups = group(samples, gpu, &mut names);

        {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            state.system.record(measurement.system);
            state.groups = groups;
            state.drives.clone_from(&drive_list);
            state.processes = count;
        }

        while started.elapsed() < INTERVAL && !stop.load(Ordering::Relaxed) {
            std::thread::sleep(POLL);
        }
    }
}

fn group(
    samples: Vec<ProcessSample>,
    gpu: Option<&HashMap<u32, f32>>,
    names: &mut HashMap<String, String>,
) -> Vec<ProcessGroup> {
    let mut groups: HashMap<String, ProcessGroup> = HashMap::new();
    for sample in samples {
        let process_gpu = gpu.map(|by_pid| by_pid.get(&sample.pid).copied().unwrap_or(0.0));
        let entry = groups.entry(sample.exe.clone()).or_insert_with(|| {
            let path = sample.path.clone().unwrap_or_default();
            let name = names.entry(sample.exe.clone()).or_insert_with(|| display_name(&sample.exe, &path)).clone();
            ProcessGroup { exe: sample.exe.clone(), name, path, ..ProcessGroup::default() }
        });
        if entry.path.is_empty()
            && let Some(path) = &sample.path
        {
            entry.path.clone_from(path);
        }
        if let Some(created) = sample.created {
            entry.instances.push((sample.pid, created));
        }
        entry.count += 1;
        entry.cpu = combine(entry.cpu, sample.cpu);
        entry.gpu = combine(entry.gpu, process_gpu);
        entry.memory = combine(entry.memory, sample.memory);
    }
    groups.into_values().collect()
}

fn display_name(exe: &str, path: &str) -> String {
    if path.is_empty() {
        Path::new(exe).file_stem().map_or_else(|| exe.to_owned(), |s| s.to_string_lossy().into_owned())
    } else {
        win::appinfo::display_name(path)
    }
}

fn combine<T: Add<Output = T>>(a: Option<T>, b: Option<T>) -> Option<T> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a + b),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(pid: u32, exe: &str, cpu: Option<f32>, memory: Option<u64>) -> ProcessSample {
        ProcessSample { pid, exe: exe.into(), path: None, created: cpu.map(|_| u64::from(pid)), cpu, memory }
    }

    #[test]
    fn groups_by_exe_and_keeps_unmeasured_as_none() {
        let gpu = HashMap::from([(1, 5.0), (2, 7.0)]);
        let groups = group(
            vec![
                sample(1, "chrome.exe", Some(1.0), Some(10)),
                sample(2, "chrome.exe", None, Some(5)),
                sample(3, "system", None, None),
            ],
            Some(&gpu),
            &mut HashMap::new(),
        );
        let chrome = groups.iter().find(|g| g.exe == "chrome.exe").unwrap();
        assert_eq!(chrome.count, 2);
        assert_eq!(chrome.instances, vec![(1, 1)]);
        assert_eq!(chrome.cpu, Some(1.0));
        assert_eq!(chrome.gpu, Some(12.0));
        assert_eq!(chrome.memory, Some(15));
        let system = groups.iter().find(|g| g.exe == "system").unwrap();
        assert_eq!(system.cpu, None);
        assert_eq!(system.memory, None);
        assert_eq!(system.name, "system");
    }
}
