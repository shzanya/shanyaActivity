use std::collections::HashMap;
use std::ptr::null_mut;

use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
    PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use super::wide;

const CPU_COUNTERS: [&str; 2] =
    [r"\Processor Information(_Total)\% Processor Utility", r"\Processor(_Total)\% Processor Time"];
const DISK_IDLE_COUNTER: &str = r"\PhysicalDisk(_Total)\% Idle Time";
const GPU_COUNTER: &str = r"\GPU Engine(*)\Utilization Percentage";

pub struct Measurement {
    pub system: SystemSample,
    pub gpu_by_pid: HashMap<u32, f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSample {
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    pub disk_active: Option<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
}

pub struct SystemSampler {
    query: PDH_HQUERY,
    cpu: Option<PDH_HCOUNTER>,
    disk_idle: Option<PDH_HCOUNTER>,
    gpu: Option<PDH_HCOUNTER>,
    system_drive: Vec<u16>,
}

impl SystemSampler {
    pub fn new() -> Self {
        let mut query: PDH_HQUERY = null_mut();
        unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) };

        let mut sampler = Self {
            query,
            cpu: None,
            disk_idle: None,
            gpu: None,
            system_drive: wide(&format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()))),
        };
        if !query.is_null() {
            sampler.cpu = CPU_COUNTERS.iter().find_map(|path| sampler.add_counter(path));
            sampler.disk_idle = sampler.add_counter(DISK_IDLE_COUNTER);
            sampler.gpu = sampler.add_counter(GPU_COUNTER);
            unsafe { PdhCollectQueryData(query) };
        }
        sampler
    }

    pub fn sample(&mut self) -> Measurement {
        if !self.query.is_null() {
            unsafe { PdhCollectQueryData(self.query) };
        }
        let (memory_used, memory_total) = memory();
        let (disk_used, disk_total) = self.disk_space();
        let gpu = self.gpu.and_then(read_array).map(|items| gpu_usage(&items));
        let system = SystemSample {
            cpu: self.cpu.and_then(read_value),
            gpu: gpu.as_ref().map(|g| g.0),
            disk_active: self.disk_idle.and_then(read_value).map(|idle| 100.0 - idle),
            memory_used,
            memory_total,
            disk_used,
            disk_total,
        };
        Measurement { system, gpu_by_pid: gpu.map(|g| g.1).unwrap_or_default() }
    }

    fn add_counter(&self, path: &str) -> Option<PDH_HCOUNTER> {
        let mut counter: PDH_HCOUNTER = null_mut();
        let status = unsafe { PdhAddEnglishCounterW(self.query, wide(path).as_ptr(), 0, &mut counter) };
        (status == 0).then_some(counter)
    }

    fn disk_space(&self) -> (u64, u64) {
        let (mut free, mut total) = (0u64, 0u64);
        unsafe { GetDiskFreeSpaceExW(self.system_drive.as_ptr(), null_mut(), &mut total, &mut free) };
        (total.saturating_sub(free), total)
    }
}

impl Drop for SystemSampler {
    fn drop(&mut self) {
        if !self.query.is_null() {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

fn memory() -> (u64, u64) {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return (0, 0);
    }
    (status.ullTotalPhys - status.ullAvailPhys, status.ullTotalPhys)
}

fn read_value(counter: PDH_HCOUNTER) -> Option<f32> {
    let mut value = PDH_FMT_COUNTERVALUE::default();
    let status = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, null_mut(), &mut value) };
    (status == 0 && value.CStatus == PDH_CSTATUS_VALID_DATA)
        .then(|| (unsafe { value.Anonymous.doubleValue } as f32).clamp(0.0, 100.0))
}

fn read_array(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    let (mut size, mut count) = (0u32, 0u32);
    let status = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, null_mut()) };
    if status == 0 {
        return Some(Vec::new());
    }
    if status != PDH_MORE_DATA {
        return None;
    }

    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr().cast())
    };
    if status != 0 {
        return None;
    }
    let items =
        unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(), count as usize) };
    Some(
        items
            .iter()
            .filter(|i| i.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA)
            .map(|item| unsafe { (pwstr_to_string(item.szName), item.FmtValue.Anonymous.doubleValue) })
            .collect(),
    )
}

fn gpu_usage(items: &[(String, f64)]) -> (f32, HashMap<u32, f32>) {
    let mut engines: HashMap<String, f64> = HashMap::new();
    let mut process_engines: HashMap<(u32, String), f64> = HashMap::new();
    for (name, value) in items {
        let key = engine_key(name);
        if let Some(pid) = instance_pid(name) {
            *process_engines.entry((pid, key.clone())).or_default() += value;
        }
        *engines.entry(key).or_default() += value;
    }

    let mut by_pid: HashMap<u32, f32> = HashMap::new();
    for ((pid, _), value) in process_engines {
        let slot = by_pid.entry(pid).or_default();
        *slot = slot.max(value.clamp(0.0, 100.0) as f32);
    }
    let total = engines.values().copied().fold(0.0, f64::max).clamp(0.0, 100.0) as f32;
    (total, by_pid)
}

fn engine_key(instance: &str) -> String {
    let luid = instance.split("luid_").nth(1).and_then(|rest| rest.split("_phys").next()).unwrap_or("");
    let engine = instance.rsplit("engtype_").next().unwrap_or(instance);
    format!("{luid}|{engine}")
}

fn instance_pid(instance: &str) -> Option<u32> {
    instance.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_instances_are_parsed() {
        let name = "pid_42_luid_0x00000000_0x0000D1A5_phys_0_eng_3_engtype_3D";
        assert_eq!(engine_key(name), "0x00000000_0x0000D1A5|3D");
        assert_eq!(instance_pid(name), Some(42));
    }

    #[test]
    fn sampler_reports_memory_and_disk() {
        let mut sampler = SystemSampler::new();
        let measurement = sampler.sample();
        assert!(measurement.system.memory_total > 0);
        assert!(measurement.system.disk_total > 0);
    }
}
