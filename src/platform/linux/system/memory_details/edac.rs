use std::fs;

use crate::MemoryModule;

use super::read_trim;

pub(super) fn modules() -> Vec<MemoryModule> {
    let Ok(entries) = fs::read_dir("/sys/devices/system/edac/mc") else {
        return Vec::new();
    };
    let mut modules = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(controller) = name
            .to_str()
            .and_then(|name| name.strip_prefix("mc"))
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(dimms) = fs::read_dir(entry.path()) else {
            continue;
        };
        for dimm in dimms.flatten() {
            let name = dimm.file_name();
            let Some(dimm_index) = name
                .to_str()
                .and_then(|name| name.strip_prefix("dimm"))
                .and_then(|value| value.parse::<u32>().ok())
            else {
                continue;
            };
            let path = dimm.path();
            modules.push(MemoryModule {
                label: read_trim(path.join("dimm_label")),
                location: read_trim(path.join("dimm_location")),
                size_bytes: read_trim(path.join("size"))
                    .and_then(|value| value.parse::<u64>().ok())
                    .map(|value| value.saturating_mul(1_024 * 1_024)),
                controller,
                dimm: dimm_index,
                memory_type: read_trim(path.join("dimm_mem_type")),
                device_type: read_trim(path.join("dimm_dev_type")),
                edac_mode: read_trim(path.join("dimm_edac_mode")),
                corrected_errors: read_trim(path.join("dimm_ce_count"))
                    .or_else(|| read_trim(path.join("ce_count")))
                    .and_then(|value| value.parse().ok()),
                uncorrected_errors: read_trim(path.join("dimm_ue_count"))
                    .or_else(|| read_trim(path.join("ue_count")))
                    .and_then(|value| value.parse().ok()),
            });
        }
    }
    modules.sort_unstable_by_key(|module| (module.controller, module.dimm));
    modules
}
