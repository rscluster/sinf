use std::fs;

use crate::ZramDevice;

use super::read;

pub(super) fn devices() -> Vec<ZramDevice> {
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return Vec::new();
    };
    let mut devices = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| name.starts_with("zram")) else {
            continue;
        };
        let path = entry.path();
        let disksize = read(path.join("disksize"))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0);
        let mut orig_data_size = 0;
        let mut compr_data_size = 0;
        let mut mem_used_total = 0;
        if let Some(stat) = read(path.join("mm_stat")) {
            let values = stat
                .split_whitespace()
                .filter_map(|value| value.parse::<u64>().ok())
                .collect::<Vec<_>>();
            orig_data_size = values.first().copied().unwrap_or(0);
            compr_data_size = values.get(1).copied().unwrap_or(0);
            mem_used_total = values.get(2).copied().unwrap_or(0);
        }
        devices.push(ZramDevice {
            name: name.to_owned(),
            disksize,
            orig_data_size,
            compr_data_size,
            mem_used_total,
            algorithm: read(path.join("comp_algorithm"))
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
        });
    }
    devices.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    devices
}
