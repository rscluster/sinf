mod brand;
mod frequency;
mod usage;

use std::sync::Arc;
use std::time::Instant;

use libc::mach_port_t;

use crate::sys::ffi::system::sysctl_mib_u32;
use crate::{Cpu, CpuRefreshKind};

pub(crate) use self::brand::get_vendor_id_and_brand;
pub(crate) use self::frequency::get_cpu_frequency;
pub(crate) use self::usage::{CpuData, CpuUsage, compute_usage_of_cpu, update_cpu_usage};

pub(crate) struct CpusWrapper {
    pub(crate) global_cpu: CpuUsage,
    pub(crate) cpus: Vec<Cpu>,
    pub(crate) got_cpu_frequency: bool,
    /// Prevents an update when not enough time has passed since the last update.
    last_update: Option<Instant>,
}

impl CpusWrapper {
    pub(crate) fn new() -> Self {
        Self {
            global_cpu: CpuUsage::new(),
            cpus: Vec::new(),
            got_cpu_frequency: false,
            last_update: None,
        }
    }

    pub(crate) fn refresh(&mut self, refresh_kind: CpuRefreshKind, port: mach_port_t) {
        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        let min_interval = crate::sys::macos::cpu::cpu_min_interval(refresh_kind);
        #[cfg(not(all(target_os = "macos", not(feature = "apple-sandbox"))))]
        let min_interval = crate::MINIMUM_CPU_UPDATE_INTERVAL;
        let need_cpu_usage_update = self
            .last_update
            .is_some_and(|last_update| last_update.elapsed() >= min_interval);

        let cpus = &mut self.cpus;
        if cpus.is_empty() {
            init_cpus(port, cpus, &mut self.global_cpu, refresh_kind);
            self.last_update = Some(Instant::now());
            self.got_cpu_frequency = refresh_kind.frequency();
            return;
        }
        if refresh_kind.frequency() && !self.got_cpu_frequency {
            let frequency = get_cpu_frequency(cpus.first().map_or("", |c| c.brand()));
            for cpu in cpus.iter_mut() {
                cpu.inner.set_frequency(frequency);
            }
            self.got_cpu_frequency = true;
        }
        if refresh_kind.usage() && need_cpu_usage_update {
            self.last_update = Some(Instant::now());
            update_cpu_usage(port, &mut self.global_cpu, |cpu_data| {
                let mut percentage = 0f32;
                for (index, cpu) in cpus.iter_mut().enumerate() {
                    let cpu_usage = compute_usage_of_cpu(cpu, &cpu_data, index);
                    cpu.inner.update(cpu_usage, Arc::clone(&cpu_data));
                    percentage += cpu.inner.cpu_usage();
                }
                (percentage, cpus.len())
            });
        }
    }
}

pub(crate) struct CpuInner {
    name: String,
    vendor_id: String,
    brand: String,
    usage: CpuUsage,
}

impl CpuInner {
    pub(crate) fn new(
        name: String,
        cpu_data: Arc<CpuData>,
        frequency: u64,
        vendor_id: String,
        brand: String,
    ) -> Self {
        Self {
            name,
            usage: CpuUsage::with_data(0., cpu_data, frequency),
            vendor_id,
            brand,
        }
    }

    pub(crate) fn set_cpu_usage(&mut self, cpu_usage: f32) {
        self.usage.set_cpu_usage(cpu_usage);
    }

    pub(crate) fn update(&mut self, cpu_usage: f32, cpu_data: Arc<CpuData>) {
        self.usage.set_cpu_usage(cpu_usage);
        self.usage.set_data(cpu_data);
    }

    pub(crate) fn data(&self) -> Arc<CpuData> {
        Arc::clone(self.usage.data())
    }

    pub(crate) fn set_frequency(&mut self, frequency: u64) {
        self.usage.set_frequency(frequency);
    }

    pub(crate) fn cpu_usage(&self) -> f32 {
        self.usage.percent()
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn frequency(&self) -> u64 {
        self.usage.frequency()
    }

    pub(crate) fn vendor_id(&self) -> &str {
        &self.vendor_id
    }

    pub(crate) fn brand(&self) -> &str {
        &self.brand
    }
}

fn init_cpus(
    port: libc::mach_port_t,
    cpus: &mut Vec<Cpu>,
    global_cpu: &mut CpuUsage,
    refresh_kind: CpuRefreshKind,
) {
    let mut mib = [libc::CTL_HW as _, libc::HW_NCPU as _];
    let num_cpu = sysctl_mib_u32(&mut mib).unwrap_or(1);

    let (vendor_id, brand) = get_vendor_id_and_brand();
    let frequency = if refresh_kind.frequency() {
        get_cpu_frequency(&brand)
    } else {
        global_cpu.frequency()
    };

    update_cpu_usage(port, global_cpu, |cpu_data| {
        let mut percentage = 0f32;
        for i in 0..num_cpu as usize {
            let mut cpu = Cpu {
                inner: CpuInner::new(
                    format!("{}", i + 1),
                    Arc::clone(&cpu_data),
                    frequency,
                    vendor_id.clone(),
                    brand.clone(),
                ),
            };
            if refresh_kind.usage() {
                let cpu_usage = compute_usage_of_cpu(&cpu, &cpu_data, i);
                cpu.inner.set_cpu_usage(cpu_usage);
                percentage += cpu.usage();
            }
            cpus.push(cpu);
        }
        (percentage, cpus.len())
    });
}

#[cfg(test)]
mod tests;
