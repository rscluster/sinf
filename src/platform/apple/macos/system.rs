use libc::mach_port_t;
use std::time::{Duration, Instant};

use crate::sys::ffi::mach::{self, CpuData};
use crate::sys::ffi::system;

pub(crate) struct SystemTimeInfo {
    timebase_to_ns: f64,
    pub(crate) timebase_to_ms: f64,
    clock_per_sec: f64,
    old_cpu_info: CpuData,
    last_update: Option<Instant>,
    prev_time_interval: f64,
    min_interval: Duration,
}

impl SystemTimeInfo {
    pub fn new(port: mach_port_t) -> Option<Self> {
        let clock_ticks_per_sec = system::clock_ticks_per_sec()?;

        // FIXME: Checking errno here might be warranted.
        let (numer, denom) = mach::timebase_info().unwrap_or_else(|| {
            sinf_debug!("mach_timebase_info failed, using default value of 1");
            (1, 1)
        });

        let old_cpu_info = match CpuData::fetch(port) {
            Some(cpu_info) => cpu_info,
            None => {
                sinf_debug!("host_processor_info failed, using old CPU tick measure system");
                return None;
            }
        };

        let nano_per_seconds = 1_000_000_000.;
        let timebase_to_ns = numer as f64 / denom as f64;
        Some(Self {
            timebase_to_ns,
            // Convert from nanoseconds (10^-9) to milliseconds (10^3).
            timebase_to_ms: timebase_to_ns / 1_000_000.,
            clock_per_sec: nano_per_seconds / clock_ticks_per_sec as f64,
            old_cpu_info,
            last_update: None,
            prev_time_interval: 0.,
            min_interval: crate::MINIMUM_CPU_UPDATE_INTERVAL,
        })
    }

    pub fn set_min_interval(&mut self, min_interval: Option<Duration>) {
        self.min_interval = min_interval.unwrap_or(crate::MINIMUM_CPU_UPDATE_INTERVAL);
    }

    pub fn get_time_interval(&mut self, port: mach_port_t) -> f64 {
        let need_cpu_usage_update = self
            .last_update
            .map(|last_update| last_update.elapsed() >= self.min_interval)
            .unwrap_or(true);
        if need_cpu_usage_update {
            let mut total = 0u32;
            let new_cpu_info = match CpuData::fetch(port) {
                Some(cpu_info) => cpu_info,
                None => return 0.,
            };
            let cpu_count = std::cmp::min(self.old_cpu_info.cpu_count(), new_cpu_info.cpu_count());
            for i in 0..cpu_count {
                for state in 0..libc::CPU_STATE_MAX {
                    let new = new_cpu_info.state(i, state);
                    let old = self.old_cpu_info.state(i, state);
                    if new > old {
                        total = total.saturating_add(new.saturating_sub(old));
                    }
                }
            }

            self.old_cpu_info = new_cpu_info;
            self.last_update = Some(Instant::now());

            // Convert the ticks to nanoseconds.
            let base_interval = total as f64 / cpu_count as f64 * self.clock_per_sec;
            let smallest = self.min_interval.as_secs_f64() * 1_000_000_000.0;
            self.prev_time_interval = if base_interval < smallest {
                smallest
            } else {
                base_interval / self.timebase_to_ns
            };
            self.prev_time_interval
        } else {
            self.prev_time_interval
        }
    }
}

#[cfg(test)]
mod test {

    use super::*;

    /// Regression test for <https://github.com/rscluster/sinf/issues/956>.
    #[test]
    fn test_getting_time_interval() {
        if crate::System::new().is_err() || cfg!(feature = "apple-sandbox") {
            return;
        }

        let port = crate::sys::ffi::mach_host_self();
        let mut info = SystemTimeInfo::new(port).unwrap();
        info.get_time_interval(port);

        std::thread::sleep(crate::MINIMUM_CPU_UPDATE_INTERVAL.saturating_mul(5));

        let val = info.get_time_interval(port);
        assert_ne!(
            val,
            crate::MINIMUM_CPU_UPDATE_INTERVAL.as_secs_f64() * 1_000_000_000.0
        );
    }
}
