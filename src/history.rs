use std::collections::VecDeque;

use crate::win::system::SystemSample;

pub const HISTORY_LEN: usize = 60;

#[derive(Clone, Debug, Default)]
pub struct Series(VecDeque<Option<f32>>);

impl Series {
    pub fn push(&mut self, value: Option<f32>) {
        if self.0.len() == HISTORY_LEN {
            self.0.pop_front();
        }
        self.0.push_back(value);
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = Option<f32>> + '_ {
        self.0.iter().copied()
    }
}

#[derive(Clone, Debug, Default)]
pub struct SystemHistory {
    pub cpu: Series,
    pub gpu: Series,
    pub memory: Series,
    pub disk: Series,
    pub latest: Option<SystemSample>,
}

impl SystemHistory {
    pub fn record(&mut self, sample: SystemSample) {
        self.cpu.push(sample.cpu);
        self.gpu.push(sample.gpu);
        self.memory.push((sample.memory_total > 0).then(|| percent(sample.memory_used, sample.memory_total)));
        self.disk.push(sample.disk_active);
        self.latest = Some(sample);
    }
}

pub fn percent(part: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { (part as f64 * 100.0 / total as f64) as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_keeps_last_values_and_gaps() {
        let mut s = Series::default();
        for i in 0..(HISTORY_LEN + 5) {
            s.push(Some(i as f32));
        }
        s.push(None);
        assert_eq!(s.values().len(), HISTORY_LEN);
        assert_eq!(s.values().last(), Some(None));
    }
}
