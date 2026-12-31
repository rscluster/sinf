use std::time::Duration;

use crate::CpuRefreshKind;

/// macOS CPU sampling floor: `CpuRefreshKind::min_interval` override or default.
pub(crate) fn cpu_min_interval(refresh_kind: CpuRefreshKind) -> Duration {
    refresh_kind
        .min_interval()
        .unwrap_or(crate::MINIMUM_CPU_UPDATE_INTERVAL)
}

#[cfg(feature = "apple-sandbox")]
pub(crate) fn get_cpu_frequency(_brand: &str) -> u64 {
    0
}

#[cfg(not(feature = "apple-sandbox"))]
pub(crate) fn get_cpu_frequency(brand: &str) -> u64 {
    let Some(core) = crate::sys::macos::ffi::pmgr_voltage_states() else {
        sinf_debug!("`voltage-states5-sram` property not found");
        return 0;
    };

    let core_length = core.len();
    if core_length < 8 {
        sinf_debug!("expected `voltage-states5-sram` buffer to have at least size 8");
        return 0;
    }

    let Ok(bytes) = core[core_length - 8..core_length - 4].try_into() else {
        return 0;
    };
    let max = u32::from_ne_bytes(bytes) as u64;

    // Check taken from https://github.com/vladkens/macmon/commit/9e05a6f6e9aee01c4cd6e01e0639ac23f5820f18.
    if brand.contains("M1") || brand.contains("M2") || brand.contains("M3") {
        max / 1_000_000
    } else {
        max / 1_000
    }
}
