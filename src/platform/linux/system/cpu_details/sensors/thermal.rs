use std::fs;

use super::super::read_trim;
use super::{SensorData, read_value};

pub(super) fn collect(data: &mut SensorData) {
    if data.system_temperature.is_some() {
        return;
    }
    let Ok(entries) = fs::read_dir("/sys/class/thermal") else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(kind) = read_trim(path.join("type")) else {
            continue;
        };
        if !kind.contains("cpu") && !kind.contains("pkg") && !kind.contains("soc") {
            continue;
        }
        let Some(value) = read_value(path.join("temp")).map(|value| value / 1_000.0) else {
            continue;
        };
        if (0.0..200.0).contains(&value) {
            data.system_temperature =
                Some(data.system_temperature.map_or(value, |max| max.max(value)));
        }
    }
}
