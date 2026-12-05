use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use super::super::read_trim;
use super::{SensorData, read_value};

struct RaplSample {
    at: Instant,
    energy: u64,
}

fn samples() -> &'static Mutex<HashMap<PathBuf, RaplSample>> {
    static SAMPLES: OnceLock<Mutex<HashMap<PathBuf, RaplSample>>> = OnceLock::new();
    SAMPLES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn hwmon_power(hwmons: &[(PathBuf, String)]) -> Option<f32> {
    let mut total = 0.0;
    let mut found = false;
    for (path, name) in hwmons {
        if name != "zenpower" && name != "fam15h_power" {
            continue;
        }
        let Ok(entries) = fs::read_dir(path) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(file_name) = file_name.to_str() else {
                continue;
            };
            if !file_name.starts_with("power")
                || !(file_name.ends_with("_input") || file_name.ends_with("_average"))
            {
                continue;
            }
            if let Some(value) = read_value(entry.path()) {
                total += value / 1_000_000.0;
                found = true;
            }
        }
    }
    found.then_some(total)
}

fn rapl_root() -> Option<PathBuf> {
    for name in ["intel-rapl", "intel-rapl-mmio"] {
        let path = Path::new("/sys/class/powercap").join(name);
        let has_packages = fs::read_dir(&path)
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .and_then(|name| name.strip_prefix("intel-rapl:"))
                    .is_some_and(|index| index.parse::<u32>().is_ok())
            });
        if has_packages {
            return Some(path);
        }
    }
    None
}

fn rapl_power() -> Option<f32> {
    let root = rapl_root()?;
    let entries = fs::read_dir(root).ok()?;
    let mut total = 0.0;
    let mut found = false;
    let mut cache = samples().lock().ok()?;

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with("intel-rapl:")
            || name
                .strip_prefix("intel-rapl:")
                .is_none_or(|index| index.parse::<u32>().is_err())
        {
            continue;
        }
        let path = entry.path();
        let Some(zone) = read_trim(path.join("name")) else {
            continue;
        };
        if !zone.starts_with("package-") {
            continue;
        }
        if let Some(power) = read_value(path.join("power_uw")) {
            total += power / 1_000_000.0;
            found = true;
            continue;
        }
        let Some(energy) =
            read_trim(path.join("energy_uj")).and_then(|value| value.parse::<u64>().ok())
        else {
            continue;
        };
        let max = read_trim(path.join("max_energy_range_uj"))
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        let now = Instant::now();
        if let Some(previous) = cache.get(&path) {
            let elapsed = now.duration_since(previous.at).as_secs_f64();
            if elapsed > 0.001 {
                let delta = if energy >= previous.energy {
                    energy - previous.energy
                } else {
                    max.saturating_sub(previous.energy).saturating_add(energy)
                };
                let watts = delta as f64 / elapsed / 1_000_000.0;
                if (0.0..10_000.0).contains(&watts) {
                    total += watts as f32;
                    found = true;
                }
            }
        }
        cache.insert(path, RaplSample { at: now, energy });
    }
    found.then_some(total)
}

pub(super) fn collect(data: &mut SensorData, hwmons: &[(PathBuf, String)]) {
    data.system_power = rapl_power().or_else(|| hwmon_power(hwmons));
}
