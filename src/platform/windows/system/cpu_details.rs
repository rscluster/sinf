use crate::sys::ffi::cpu::{
    processor_caches, processor_cores, processor_flags, processor_frequencies, processor_packages,
};
use crate::sys::ffi::power::active_scheme_info;
use crate::{Cpu, CpuCache, CpuCore, CpuDetails, CpuSocket, CpuState};

pub(crate) fn cpu_details(cpus: &[Cpu]) -> CpuDetails {
    let frequencies = processor_frequencies(cpus.len());
    let scheme = active_scheme_info();
    let governor = scheme.as_ref().and_then(|scheme| scheme.name.clone());
    let min_percent = scheme
        .as_ref()
        .and_then(|scheme| scheme.throttle_min_percent);
    let per_cpu = cpus
        .iter()
        .enumerate()
        .map(|(index, cpu)| {
            let frequency = frequencies.get(index).copied().unwrap_or_default();
            let max_mhz = if frequency.max_mhz > 0 {
                frequency.max_mhz
            } else {
                cpu.frequency()
            };
            CpuState {
                cpu_index: index,
                governor: governor.clone(),
                min_frequency_mhz: min_percent
                    .map(|percent| max_mhz.saturating_mul(u64::from(percent)) / 100)
                    .filter(|value| *value > 0),
                max_frequency_mhz: Some(max_mhz),
                temperature_celsius: None,
                power_watts: None,
            }
        })
        .collect();

    let cores = processor_cores();
    let packages = processor_packages();
    let mut sockets = Vec::new();
    if packages.is_empty() {
        if !cores.is_empty() {
            sockets.push(CpuSocket {
                id: 0,
                cores: cores
                    .into_iter()
                    .enumerate()
                    .map(|(index, core)| CpuCore {
                        id: index as u32,
                        cpus: core.cpus,
                    })
                    .collect(),
            });
        }
    } else {
        for (package_index, package) in packages.into_iter().enumerate() {
            let mut socket_cores = Vec::new();
            for (core_index, core) in cores.iter().enumerate() {
                if core.cpus.iter().any(|cpu| package.cpus.contains(cpu)) {
                    socket_cores.push(CpuCore {
                        id: core_index as u32,
                        cpus: core.cpus.clone(),
                    });
                }
            }
            if !socket_cores.is_empty() {
                sockets.push(CpuSocket {
                    id: package_index as u32,
                    cores: socket_cores,
                });
            }
        }
    }

    let caches = processor_caches()
        .into_iter()
        .filter(|cache| cache.size_bytes > 0)
        .map(|cache| CpuCache {
            level: cache.level,
            kind: cache.kind,
            size_bytes: cache.size_bytes,
            shared_cpus: cache.shared_cpus,
        })
        .collect();

    #[cfg(feature = "component")]
    let temperature_celsius = crate::sys::component::current_temperature();
    #[cfg(not(feature = "component"))]
    let temperature_celsius = None;

    CpuDetails {
        flags: processor_flags(),
        sockets,
        caches,
        per_cpu,
        temperature_celsius,
        power_watts: None,
        vendor_id: None,
        model_name: None,
        family: None,
        model: None,
        stepping: None,
        microcode: None,
    }
}
