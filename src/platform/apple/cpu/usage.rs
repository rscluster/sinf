use std::sync::Arc;

use libc::mach_port_t;

use crate::Cpu;

pub(crate) use crate::sys::ffi::mach::CpuData;

pub(crate) struct CpuUsage {
    percent: f32,
    data: Arc<CpuData>,
    // The frequency cannot be set per CPU, so it is stored in the CPU usage.
    frequency: u64,
}

impl CpuUsage {
    pub(crate) fn new() -> Self {
        Self {
            percent: 0.,
            data: Arc::new(CpuData::empty()),
            frequency: 0,
        }
    }

    pub(crate) fn with_data(percent: f32, data: Arc<CpuData>, frequency: u64) -> Self {
        Self {
            percent,
            data,
            frequency,
        }
    }

    pub(crate) fn percent(&self) -> f32 {
        self.percent
    }

    pub(crate) fn set_cpu_usage(&mut self, value: f32) {
        self.percent = value;
    }

    pub(crate) fn data(&self) -> &Arc<CpuData> {
        &self.data
    }

    pub(crate) fn set_data(&mut self, data: Arc<CpuData>) {
        self.data = data;
    }

    pub(crate) fn frequency(&self) -> u64 {
        self.frequency
    }

    pub(crate) fn set_frequency(&mut self, frequency: u64) {
        self.frequency = frequency;
    }
}

#[inline]
fn get_in_use(cpu_info: &CpuData, cpu_index: usize) -> i64 {
    let user = cpu_info.state(cpu_index, libc::CPU_STATE_USER) as i64;
    let system = cpu_info.state(cpu_index, libc::CPU_STATE_SYSTEM) as i64;
    let nice = cpu_info.state(cpu_index, libc::CPU_STATE_NICE) as i64;

    user.saturating_add(system).saturating_add(nice)
}

#[inline]
fn get_idle(cpu_info: &CpuData, cpu_index: usize) -> u32 {
    cpu_info.state(cpu_index, libc::CPU_STATE_IDLE)
}

pub(crate) fn compute_usage_of_cpu(cpu: &Cpu, cpu_info: &CpuData, cpu_index: usize) -> f32 {
    let old_cpu_info = cpu.inner.data();

    let (in_use, idle) = if old_cpu_info.same_allocation(cpu_info) {
        (
            get_in_use(cpu_info, cpu_index),
            get_idle(cpu_info, cpu_index),
        )
    } else {
        let new_in_use = get_in_use(cpu_info, cpu_index);
        let old_in_use = get_in_use(old_cpu_info.as_ref(), cpu_index);
        let new_idle = get_idle(cpu_info, cpu_index);
        let old_idle = get_idle(old_cpu_info.as_ref(), cpu_index);

        (
            new_in_use.saturating_sub(old_in_use),
            new_idle.saturating_sub(old_idle),
        )
    };
    let total = in_use.saturating_add(i64::from(idle));
    if total == 0 {
        return 0.;
    }
    (in_use as f32 / total as f32) * 100.
}

pub(crate) fn update_cpu_usage<F: FnOnce(Arc<CpuData>) -> (f32, usize)>(
    port: mach_port_t,
    global_cpu: &mut CpuUsage,
    f: F,
) {
    if let Some(cpu_data) = CpuData::fetch(port) {
        let cpu_data = Arc::new(cpu_data);
        let (total_percentage, len) = f(cpu_data);
        if len == 0 {
            global_cpu.set_cpu_usage(0.);
        } else {
            global_cpu.set_cpu_usage(total_percentage / len as f32);
        }
    } else {
        global_cpu.set_cpu_usage(0.);
    }
}
