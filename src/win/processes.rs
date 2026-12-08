use std::collections::HashMap;
use std::time::Instant;

use windows_sys::Win32::Foundation::{FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};

use super::{OwnedHandle, from_wide};

const UNIX_EPOCH_FILETIME: u64 = 116_444_736_000_000_000;
const TICKS_PER_SECOND: f64 = 10_000_000.0;

#[derive(Clone, Debug)]
pub struct ProcessSample {
    pub pid: u32,
    pub exe: String,
    pub path: Option<String>,
    pub created: Option<u64>,
    pub cpu: Option<f32>,
    pub memory: Option<u64>,
}

pub struct ProcessSampler {
    cpu_times: HashMap<(u32, u64), u64>,
    paths: HashMap<(u32, u64), Option<String>>,
    last: Instant,
    cpus: f64,
}

impl ProcessSampler {
    pub fn new() -> Self {
        Self {
            cpu_times: HashMap::new(),
            paths: HashMap::new(),
            last: Instant::now(),
            cpus: std::thread::available_parallelism().map_or(1, |n| n.get()) as f64,
        }
    }

    pub fn sample(&mut self) -> Vec<ProcessSample> {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f64() * TICKS_PER_SECOND * self.cpus;
        self.last = now;

        let mut cpu_times = HashMap::new();
        let mut paths = HashMap::new();
        let samples = snapshot()
            .into_iter()
            .map(|(pid, exe)| {
                let Some(process) = open(pid) else {
                    return ProcessSample { pid, exe, path: None, created: None, cpu: None, memory: None };
                };
                let times = times(&process);
                let key = times.map(|(created, _)| (pid, created));
                let cpu = times.and_then(|(created, cpu_time)| {
                    cpu_times.insert((pid, created), cpu_time);
                    let previous = self.cpu_times.get(&(pid, created))?;
                    Some(((cpu_time.saturating_sub(*previous)) as f64 / elapsed * 100.0).clamp(0.0, 100.0) as f32)
                });
                let path = match key {
                    Some(key) => {
                        let path = self.paths.remove(&key).unwrap_or_else(|| image_path(&process));
                        paths.insert(key, path.clone());
                        path
                    }
                    None => image_path(&process),
                };
                ProcessSample {
                    pid,
                    exe,
                    path,
                    created: key.map(|(_, created)| created),
                    cpu,
                    memory: memory(&process),
                }
            })
            .collect();

        self.cpu_times = cpu_times;
        self.paths = paths;
        samples
    }
}

pub fn terminate(pid: u32, created: u64) -> bool {
    let Some(process) =
        OwnedHandle::new(unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })
    else {
        return false;
    };
    let same_process = times(&process).is_some_and(|(started, _)| started == created);
    same_process && unsafe { TerminateProcess(process.0, 1) } != 0
}

pub(crate) fn open(pid: u32) -> Option<OwnedHandle> {
    if pid == 0 {
        return None;
    }
    OwnedHandle::new(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })
}

pub(crate) fn image_path(process: &OwnedHandle) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) };
    (ok != 0).then(|| from_wide(&buf[..len as usize]))
}

pub fn started_unix(process: &OwnedHandle) -> Option<i64> {
    let (created, _) = times(process)?;
    Some((created.saturating_sub(UNIX_EPOCH_FILETIME) as f64 / TICKS_PER_SECOND) as i64)
}

fn times(process: &OwnedHandle) -> Option<(u64, u64)> {
    let mut stamps = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    let [created, exited, kernel, user] = &mut stamps;
    let ok = unsafe { GetProcessTimes(process.0, created, exited, kernel, user) };
    (ok != 0).then(|| (ticks(created), ticks(kernel) + ticks(user)))
}

fn memory(process: &OwnedHandle) -> Option<u64> {
    let mut counters =
        PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    let ok = unsafe { K32GetProcessMemoryInfo(process.0, &mut counters, counters.cb) };
    (ok != 0).then_some(counters.WorkingSetSize as u64)
}

fn ticks(time: &FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

fn snapshot() -> Vec<(u32, String)> {
    let handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if handle == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let snapshot = OwnedHandle(handle);
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut processes = Vec::new();
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
    while more {
        if entry.th32ProcessID != 0 {
            processes.push((entry.th32ProcessID, from_wide(&entry.szExeFile).to_lowercase()));
        }
        more = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
    }
    processes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_itself_with_memory_and_cpu_on_second_sample() {
        let mut sampler = ProcessSampler::new();
        sampler.sample();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let own = std::process::id();
        let me = sampler.sample().into_iter().find(|p| p.pid == own).expect("own process listed");
        assert!(me.memory.unwrap_or(0) > 0);
        assert!(me.cpu.is_some());
        assert!(me.path.is_some());
        assert!(started_unix(&open(own).unwrap()).unwrap() > 1_600_000_000);
    }
}
