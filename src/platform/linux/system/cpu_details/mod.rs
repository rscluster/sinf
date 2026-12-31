mod identity;
mod parallel;
mod sensors;
mod topology;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::sys::utils::parse_cpu_list;
use crate::{Cpu, CpuDetails, CpuState};

fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    read(path)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn cpu_indices() -> Vec<usize> {
    let mut indices = fs::read_dir("/sys/devices/system/cpu")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            name.strip_prefix("cpu")?.parse::<usize>().ok()
        })
        .collect::<Vec<_>>();
    indices.sort_unstable();
    if let Some(online) = read_trim("/sys/devices/system/cpu/online") {
        let online = parse_cpu_list(&online);
        indices.retain(|index| online.contains(index));
    }
    indices
}

fn flags_from_content(content: &str) -> Vec<String> {
    let mut flags = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for line in content.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if !matches!(key.trim(), "flags" | "Features") {
            continue;
        }
        for flag in value.split_whitespace() {
            if seen.insert(flag) {
                flags.push(flag.to_owned());
            }
        }
        break;
    }
    flags
}

fn state(index: usize) -> CpuState {
    let base = PathBuf::from(format!("/sys/devices/system/cpu/cpu{index}"));
    let frequency = |name: &str| {
        read_trim(base.join("cpufreq").join(name))
            .and_then(|value| value.parse::<u64>().ok())
            .map(|khz| khz / 1_000)
    };
    CpuState {
        cpu_index: index,
        governor: read_trim(base.join("cpufreq/scaling_governor")),
        min_frequency_mhz: frequency("cpuinfo_min_freq"),
        max_frequency_mhz: frequency("cpuinfo_max_freq"),
        temperature_celsius: None,
        power_watts: None,
    }
}

pub(crate) fn cpu_details(cpus: &[Cpu]) -> CpuDetails {
    let indices = cpu_indices();
    let indices = if indices.is_empty() {
        (0..cpus.len()).collect()
    } else {
        indices
    };
    let ((sockets, caches), mut per_cpu) = if indices.len() >= 32 {
        parallel::join(
            || topology::topology_and_caches(&indices),
            || parallel::map(&indices, |index| state(*index)),
        )
    } else {
        (
            topology::topology_and_caches(&indices),
            parallel::map(&indices, |index| state(*index)),
        )
    };
    if per_cpu.is_empty() {
        per_cpu = CpuDetails::from_cpus(cpus).per_cpu;
    }
    let sensors = sensors::collect(&sockets);
    for cpu in &mut per_cpu {
        cpu.temperature_celsius = sensors.cpu_temperature.get(&cpu.cpu_index).copied();
    }
    // `/proc/cpuinfo` is read once for both identity and feature flags.
    let cpuinfo = read("/proc/cpuinfo");
    let identity = cpuinfo
        .as_deref()
        .map(identity::parse_identity)
        .unwrap_or_default();
    let flags = cpuinfo
        .as_deref()
        .map(flags_from_content)
        .unwrap_or_default();
    CpuDetails {
        flags,
        sockets,
        caches,
        per_cpu,
        temperature_celsius: sensors.system_temperature,
        power_watts: sensors.system_power,
        vendor_id: identity.vendor_id,
        model_name: identity.model_name,
        family: identity.family,
        model: identity.model,
        stepping: identity.stepping,
        microcode: identity.microcode,
    }
}
