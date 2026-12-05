use crate::{MemoryPressure, Pressure};

use super::read;

fn parse(content: &str) -> Option<Pressure> {
    content.lines().find_map(|line| {
        let line = line.strip_prefix("some ")?;
        let mut pressure = Pressure::default();
        for field in line.split_whitespace() {
            let Some((key, value)) = field.split_once('=') else {
                continue;
            };
            match key {
                "avg10" => pressure.avg10 = value.parse().unwrap_or_default(),
                "avg60" => pressure.avg60 = value.parse().unwrap_or_default(),
                "avg300" => pressure.avg300 = value.parse().unwrap_or_default(),
                "total" => pressure.total_micros = value.parse().unwrap_or_default(),
                _ => {}
            }
        }
        Some(pressure)
    })
}

pub(super) fn pressure() -> MemoryPressure {
    MemoryPressure {
        cpu: read("/proc/pressure/cpu").and_then(|content| parse(&content)),
        memory: read("/proc/pressure/memory").and_then(|content| parse(&content)),
        io: read("/proc/pressure/io").and_then(|content| parse(&content)),
    }
}
