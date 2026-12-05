use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::CpuSocket;

use super::super::read_trim;
use super::{SensorData, read_value};

fn die_packages() -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/sys/devices/system/cpu") else {
        return Vec::new();
    };
    let mut pairs = BTreeSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| name.starts_with("cpu")) else {
            continue;
        };
        if name == "cpufreq" || name == "cpuidle" {
            continue;
        }
        let path = entry.path();
        let package = read_trim(path.join("topology/physical_package_id"))
            .and_then(|value| value.parse::<u32>().ok());
        let die = read_trim(path.join("topology/die_id"))
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        if let Some(package) = package {
            pairs.insert((package, die));
        }
    }
    pairs.into_iter().map(|(package, _)| package).collect()
}

fn set_cpu_temperature(
    sockets: &[CpuSocket],
    package: Option<u32>,
    core: u32,
    value: f32,
    data: &mut SensorData,
) {
    let Some(socket) = sockets
        .iter()
        .find(|socket| package.is_none_or(|package| socket.id == package))
    else {
        return;
    };
    let Some(core) = socket.cores.iter().find(|candidate| candidate.id == core) else {
        return;
    };
    for cpu in &core.cpus {
        data.cpu_temperature
            .entry(*cpu)
            .and_modify(|current| *current = current.max(value))
            .or_insert(value);
    }
}

fn read_labels(path: &Path) -> Vec<(String, f32)> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut values = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(index) = name
            .strip_prefix("temp")
            .and_then(|name| name.strip_suffix("_input"))
            .and_then(|index| index.parse::<u32>().ok())
        else {
            continue;
        };
        let Some(value) = read_value(entry.path()).map(|value| value / 1_000.0) else {
            continue;
        };
        if !(0.0..200.0).contains(&value) {
            continue;
        }
        let label = read_trim(path.join(format!("temp{index}_label")))
            .unwrap_or_else(|| format!("temp{index}"));
        values.push((label, value));
    }
    values
}

fn collect_coretemp(path: &Path, sockets: &[CpuSocket], data: &mut SensorData, packages: &[u32]) {
    let values = read_labels(path);
    let package = values.iter().find_map(|(label, _)| {
        let number = label.strip_prefix("Package id ")?.parse::<u32>().ok()?;
        Some(
            packages
                .get(number as usize)
                .copied()
                .filter(|package| sockets.iter().any(|socket| socket.id == *package))
                .unwrap_or(number),
        )
    });

    for (label, value) in values {
        data.system_temperature = Some(data.system_temperature.map_or(value, |max| max.max(value)));
        if label.starts_with("Package id ") {
            continue;
        }
        if let Some(number) = label
            .strip_prefix("Core ")
            .and_then(|value| value.parse::<u32>().ok())
        {
            set_cpu_temperature(sockets, package, number, value, data);
        }
    }
}

fn collect_k10(path: &Path, data: &mut SensorData) {
    for (label, value) in read_labels(path) {
        if label == "Tdie" || label == "Tctl" || label.starts_with("Tccd") {
            data.system_temperature =
                Some(data.system_temperature.map_or(value, |max| max.max(value)));
        }
    }
}

fn collect_peci(name: &str, path: &Path, sockets: &[CpuSocket], data: &mut SensorData) {
    let Some(package) = name
        .strip_prefix("peci_cputemp.cpu")
        .and_then(|value| value.parse::<u32>().ok())
    else {
        return;
    };
    for (label, value) in read_labels(path) {
        data.system_temperature = Some(data.system_temperature.map_or(value, |max| max.max(value)));
        if let Some(core) = label
            .strip_prefix("Core ")
            .and_then(|value| value.parse::<u32>().ok())
        {
            set_cpu_temperature(sockets, Some(package), core, value, data);
        }
    }
}

pub(super) fn collect(sockets: &[CpuSocket], data: &mut SensorData, hwmons: &[(PathBuf, String)]) {
    let packages = die_packages();
    for (path, name) in hwmons {
        match name.as_str() {
            "coretemp" => collect_coretemp(path, sockets, data, &packages),
            "k10temp" | "zenpower" => collect_k10(path, data),
            name if name.starts_with("peci_cputemp.cpu") => {
                collect_peci(name, path, sockets, data);
            }
            _ => {}
        }
    }
}
