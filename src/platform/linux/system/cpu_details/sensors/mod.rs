mod coretemp;
mod power;
mod thermal;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::CpuSocket;

use super::read_trim;

#[derive(Default)]
pub(super) struct SensorData {
    pub(super) system_temperature: Option<f32>,
    pub(super) system_power: Option<f32>,
    pub(super) cpu_temperature: BTreeMap<usize, f32>,
}

pub(super) fn collect(sockets: &[CpuSocket]) -> SensorData {
    let mut data = SensorData::default();
    let hwmons = hwmon_dirs();
    coretemp::collect(sockets, &mut data, &hwmons);
    thermal::collect(&mut data);
    power::collect(&mut data, &hwmons);
    data
}

fn hwmon_dirs() -> Vec<(PathBuf, String)> {
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = read_trim(path.join("name"))?;
            Some((path, name))
        })
        .collect()
}

fn read_value(path: impl AsRef<Path>) -> Option<f32> {
    read_trim(path).and_then(|value| value.parse().ok())
}
