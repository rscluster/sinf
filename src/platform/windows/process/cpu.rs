use std::time::Instant;

use crate::sys::MINIMUM_CPU_UPDATE_INTERVAL;
use crate::sys::ffi::process::{SystemTimes, process_times, system_times};

use super::ProcessInner;
use super::times::check_sub;

const FILETIMES_PER_MILLISECONDS: u64 = 10_000;

pub(super) struct CPUsageCalculationValues {
    old_process_sys_cpu: u64,
    old_process_user_cpu: u64,
    old_system_sys_cpu: u64,
    old_system_user_cpu: u64,
    pub(super) last_update: Instant,
}

impl CPUsageCalculationValues {
    pub(super) fn new() -> Self {
        Self {
            old_process_sys_cpu: 0,
            old_process_user_cpu: 0,
            old_system_sys_cpu: 0,
            old_system_user_cpu: 0,
            last_update: Instant::now(),
        }
    }
}

/// Consider the following before changing this function: <https://github.com/rscluster/sinf/issues/459>
pub(crate) fn compute_cpu_usage(p: &mut ProcessInner, nb_cpus: u64) {
    let need_update = p.cpu_calc_values.last_update.elapsed() >= MINIMUM_CPU_UPDATE_INTERVAL;

    let process_times = p.get_handle().and_then(process_times);
    let sys = process_times.as_ref().map_or(0, |times| times.kernel);
    let user = process_times.as_ref().map_or(0, |times| times.user);
    let system_times = system_times().unwrap_or(SystemTimes { kernel: 0, user: 0 });

    p.cpu_calc_values.last_update = Instant::now();

    let global_kernel_time = system_times.kernel;
    let global_user_time = system_times.user;

    p.accumulated_cpu_time = user.saturating_add(sys) / FILETIMES_PER_MILLISECONDS;
    if !need_update {
        return;
    }
    let delta_global_kernel_time =
        check_sub(global_kernel_time, p.cpu_calc_values.old_system_sys_cpu);
    let delta_global_user_time = check_sub(global_user_time, p.cpu_calc_values.old_system_user_cpu);
    let delta_user_time = check_sub(user, p.cpu_calc_values.old_process_user_cpu);
    let delta_sys_time = check_sub(sys, p.cpu_calc_values.old_process_sys_cpu);

    p.cpu_calc_values.old_process_user_cpu = user;
    p.cpu_calc_values.old_process_sys_cpu = sys;
    p.cpu_calc_values.old_system_user_cpu = global_user_time;
    p.cpu_calc_values.old_system_sys_cpu = global_kernel_time;

    let denominator = delta_global_user_time.saturating_add(delta_global_kernel_time) as f32;

    if denominator < 0.00001 {
        p.cpu_usage = 0.;
        return;
    }

    p.cpu_usage = 100.0
        * (delta_user_time.saturating_add(delta_sys_time) as f32 / denominator)
        * nb_cpus as f32;
}
