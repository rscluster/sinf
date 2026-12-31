mod topology;

use crate::{Cpu, CpuRefreshKind, LoadAvg};

pub(crate) use self::topology::{get_physical_core_count, init_cpus};
#[cfg(feature = "gpu")]
pub(crate) use crate::sys::ffi::cpu::Query;
pub(crate) use crate::sys::ffi::cpu::get_frequencies;

pub(crate) fn get_load_average() -> Result<LoadAvg, crate::Error> {
    Err(crate::Error::Unsupported)
}

pub(crate) struct CpusWrapper {
    pub(crate) global: CpuUsage,
    cpus: Vec<Cpu>,
    times: Option<Vec<(i64, i64)>>,
}

impl CpusWrapper {
    pub fn new() -> Self {
        Self {
            global: CpuUsage { percent: 0f32 },
            cpus: Vec::new(),
            times: None,
        }
    }

    pub fn global_cpu_usage(&self) -> f32 {
        self.global.percent
    }

    pub fn cpus(&self) -> &[Cpu] {
        &self.cpus
    }

    pub(crate) fn init_if_needed(&mut self, refresh_kind: CpuRefreshKind) {
        if self.cpus.is_empty() {
            self.cpus = init_cpus(refresh_kind);
        }
    }

    pub fn len(&mut self) -> usize {
        self.init_if_needed(CpuRefreshKind::nothing());
        self.cpus.len()
    }

    pub fn iter_mut(&mut self, refresh_kind: CpuRefreshKind) -> impl Iterator<Item = &mut Cpu> {
        self.init_if_needed(refresh_kind);
        self.cpus.iter_mut()
    }

    pub fn get_frequencies(&mut self) {
        let frequencies = get_frequencies(self.cpus.len());

        for (cpu, frequency) in self.cpus.iter_mut().zip(frequencies) {
            cpu.inner.set_frequency(frequency);
        }
    }

    /// Samples per-processor time deltas without PDH: the first call sets the
    /// baseline, later calls publish per-core and global usage.
    pub(crate) fn refresh_usage(&mut self, refresh_kind: CpuRefreshKind) {
        let Some(now) = crate::sys::ffi::cpu_times::processor_times() else {
            sinf_debug!("processor times unavailable");
            return;
        };
        let Some(previous) = self.times.replace(now) else {
            return;
        };
        let Some(now) = self.times.as_ref() else {
            return;
        };
        if previous.len() != now.len() {
            return;
        }

        let mut per_cpu = Vec::with_capacity(now.len());
        let (mut total_idle, mut total_time) = (0i64, 0i64);
        for (&(idle, total), &(old_idle, old_total)) in now.iter().zip(previous.iter()) {
            let delta_idle = idle.saturating_sub(old_idle);
            let delta_total = total.saturating_sub(old_total);
            per_cpu.push(usage_percent(delta_idle, delta_total));
            total_idle += delta_idle;
            total_time += delta_total;
        }
        for (cpu, usage) in self.iter_mut(refresh_kind).zip(per_cpu) {
            cpu.inner.set_cpu_usage(usage);
        }
        self.global
            .set_cpu_usage(usage_percent(total_idle, total_time));
    }
}

fn usage_percent(delta_idle: i64, delta_total: i64) -> f32 {
    if delta_total <= 0 {
        return 0.0;
    }
    let busy = (delta_total - delta_idle.max(0)).max(0) as f64;
    (busy / delta_total as f64 * 100.0).clamp(0.0, 100.0) as f32
}

pub(crate) struct CpuUsage {
    percent: f32,
}

impl CpuUsage {
    pub(crate) fn set_cpu_usage(&mut self, value: f32) {
        self.percent = value;
    }
}

pub(crate) struct CpuInner {
    name: String,
    vendor_id: String,
    usage: CpuUsage,
    brand: String,
    frequency: u64,
}

impl CpuInner {
    pub(crate) fn cpu_usage(&self) -> f32 {
        self.usage.percent
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn frequency(&self) -> u64 {
        self.frequency
    }

    pub(crate) fn vendor_id(&self) -> &str {
        &self.vendor_id
    }

    pub(crate) fn brand(&self) -> &str {
        &self.brand
    }

    pub(crate) fn new_with_values(
        name: String,
        vendor_id: String,
        brand: String,
        frequency: u64,
    ) -> Self {
        Self {
            name,
            usage: CpuUsage { percent: 0f32 },
            vendor_id,
            brand,
            frequency,
        }
    }

    pub(crate) fn set_cpu_usage(&mut self, value: f32) {
        self.usage.set_cpu_usage(value);
    }

    pub(crate) fn set_frequency(&mut self, value: u64) {
        self.frequency = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_percent_bounds() {
        assert_eq!(usage_percent(100, 100), 0.0);
        assert_eq!(usage_percent(0, 100), 100.0);
        assert_eq!(usage_percent(0, 0), 0.0);
        assert_eq!(usage_percent(150, 100), 0.0);
    }

    #[test]
    fn usage_refresh_publishes_bounded_deltas() {
        let mut wrapper = CpusWrapper::new();
        let kind = CpuRefreshKind::everything();
        wrapper.refresh_usage(kind);
        std::thread::sleep(std::time::Duration::from_millis(60));
        wrapper.refresh_usage(kind);
        assert!(!wrapper.cpus().is_empty());
        assert!(
            wrapper
                .cpus()
                .iter()
                .all(|cpu| (0.0..=100.0).contains(&cpu.usage()))
        );
        assert!((0.0..=100.0).contains(&wrapper.global_cpu_usage()));
    }
}
