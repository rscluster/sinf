use std::fs;
use std::path::{Path, PathBuf};

use crate::DiskHealth;

use super::super::DiskInner;
use super::super::helpers::get_actual_device_name;
use super::mounts::{block_path, parent_device};
use super::read_trim;
use super::smart;

fn health_paths(name: &str) -> Vec<PathBuf> {
    let mut paths = vec![block_path(name)];
    let mut device = name.to_owned();
    if let Some(parent) = parent_device(name)
        && parent != name
    {
        device = parent.clone();
        paths.push(block_path(&parent));
    }
    if let Some(rest) = device.strip_prefix("nvme")
        && let Some(position) = rest.find('n')
    {
        let controller = format!("nvme{}", &rest[..position]);
        paths.push(Path::new("/sys/class/nvme").join(controller));
    }
    paths
}

fn read_first(paths: &[PathBuf], name: &str) -> Option<String> {
    paths.iter().find_map(|path| read_trim(path.join(name)))
}

fn read_first_any(paths: &[PathBuf], names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| read_first(paths, name))
}

fn read_number(paths: &[PathBuf], name: &str) -> Option<u64> {
    read_first(paths, name).and_then(|value| {
        value
            .split_whitespace()
            .next()
            .and_then(|value| value.parse().ok())
    })
}

fn read_temperature(directory: &Path) -> Option<f32> {
    read_trim(directory.join("temp1_input"))
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| (0.0..200_000.0).contains(value))
        .map(|value| value / 1_000.0)
}

fn device_temperature(paths: &[PathBuf]) -> Option<f32> {
    for path in paths {
        for hwmon in [path.join("hwmon"), path.join("device/hwmon")] {
            if let Ok(entries) = fs::read_dir(&hwmon) {
                for entry in entries.flatten() {
                    if let Some(value) = read_temperature(&entry.path()) {
                        return Some(value);
                    }
                }
            }
        }
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with("hwmon")
                    && let Some(value) = read_temperature(&entry.path())
                {
                    return Some(value);
                }
            }
        }
    }
    None
}

pub(crate) fn health(inner: &DiskInner) -> Option<DiskHealth> {
    let name = inner
        .actual_device_name
        .clone()
        .unwrap_or_else(|| get_actual_device_name(&inner.device_name));
    let paths = health_paths(&name);
    if paths.iter().all(|path| !path.exists()) {
        return None;
    }
    let state = read_first_any(&paths, &["device/state", "state"]);
    let healthy = state.and_then(|state| match state.as_str() {
        "running" | "live" => Some(true),
        "failed" | "offline" | "dead" => Some(false),
        _ => None,
    });
    let mut health = DiskHealth {
        healthy,
        temperature_celsius: device_temperature(&paths),
        wear_level_percent: read_first_any(
            &paths,
            &["device/percentage_used", "device/wear_leveling"],
        )
        .and_then(|value| value.parse().ok()),
        power_on_hours: read_number(&paths, "device/power_on_hours")
            .or_else(|| read_number(&paths, "device/power_on_time")),
        reallocated_sectors: read_number(&paths, "device/reallocated_sector_ct"),
        pending_sectors: read_number(&paths, "device/current_pending_sector"),
        media_errors: read_number(&paths, "device/media_errors"),
        model: read_first_any(&paths, &["device/model", "model", "device/name"]),
        serial: read_first_any(&paths, &["device/serial", "serial"]),
        firmware: read_first_any(
            &paths,
            &["device/rev", "device/firmware_rev", "firmware_rev"],
        ),
    };
    let device = parent_device(&name).unwrap_or(name);
    if let Some(smart) = smart::read(&device, inner.kind() == crate::DiskKind::SSD) {
        health.healthy = smart.healthy.or(health.healthy);
        health.temperature_celsius = smart.temperature_celsius.or(health.temperature_celsius);
        health.wear_level_percent = smart.wear_level_percent.or(health.wear_level_percent);
        health.power_on_hours = smart.power_on_hours.or(health.power_on_hours);
        health.reallocated_sectors = smart.reallocated_sectors.or(health.reallocated_sectors);
        health.pending_sectors = smart.pending_sectors.or(health.pending_sectors);
        health.media_errors = smart.media_errors.or(health.media_errors);
    }
    Some(health)
}
