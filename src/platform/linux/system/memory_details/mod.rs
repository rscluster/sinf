mod edac;
mod numa;
mod pressure;
mod zram;

use std::fs;
use std::path::Path;

use crate::{HugePages, MemoryDetails};

pub(super) fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub(super) fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    read(path)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

#[derive(Default)]
struct MemInfo {
    total: u64,
    free: u64,
    available: Option<u64>,
    buffers: u64,
    cached: u64,
    shared: u64,
    slab_reclaimable: u64,
    swap_total: u64,
    swap_free: u64,
    huge_total: Option<u64>,
    huge_free: Option<u64>,
    huge_reserved: Option<u64>,
    huge_surplus: Option<u64>,
    huge_size: Option<u64>,
}

impl MemInfo {
    fn parse(content: &str) -> Self {
        let mut info = Self::default();
        for line in content.lines() {
            let mut parts = line.split_whitespace();
            let Some(key) = parts.next() else {
                continue;
            };
            let Some(value) = parts.next().and_then(|value| value.parse::<u64>().ok()) else {
                continue;
            };
            match key.trim_end_matches(':') {
                "MemTotal" => info.total = value.saturating_mul(1_024),
                "MemFree" => info.free = value.saturating_mul(1_024),
                "MemAvailable" => info.available = Some(value.saturating_mul(1_024)),
                "Buffers" => info.buffers = value.saturating_mul(1_024),
                "Cached" => info.cached = value.saturating_mul(1_024),
                "Shmem" => info.shared = value.saturating_mul(1_024),
                "SReclaimable" => info.slab_reclaimable = value.saturating_mul(1_024),
                "SwapTotal" => info.swap_total = value.saturating_mul(1_024),
                "SwapFree" => info.swap_free = value.saturating_mul(1_024),
                "HugePages_Total" => info.huge_total = Some(value),
                "HugePages_Free" => info.huge_free = Some(value),
                "HugePages_Rsvd" => info.huge_reserved = Some(value),
                "HugePages_Surp" => info.huge_surplus = Some(value),
                "Hugepagesize" => info.huge_size = Some(value.saturating_mul(1_024)),
                _ => {}
            }
        }
        info
    }
}

pub(crate) fn memory_details() -> MemoryDetails {
    let info = read("/proc/meminfo")
        .map(|content| MemInfo::parse(&content))
        .unwrap_or_default();
    let available = info.available.unwrap_or_else(|| {
        info.free
            .saturating_add(info.buffers)
            .saturating_add(info.cached)
            .saturating_add(info.slab_reclaimable)
            .saturating_sub(info.shared)
    });
    let huge_pages = info.huge_total.map(|total| HugePages {
        total,
        free: info.huge_free.unwrap_or(0),
        reserved: info.huge_reserved.unwrap_or(0),
        surplus: info.huge_surplus.unwrap_or(0),
        size_bytes: info.huge_size.unwrap_or(0),
    });
    let (pressure, numa_nodes, zram_devices, modules) = (
        pressure::pressure(),
        numa::nodes(),
        zram::devices(),
        edac::modules(),
    );
    MemoryDetails {
        total: info.total,
        free: info.free,
        available,
        used: info.total.saturating_sub(available),
        buffers: info.buffers,
        cached: info.cached,
        shared: info.shared,
        slab_reclaimable: info.slab_reclaimable,
        swap_total: info.swap_total,
        swap_free: info.swap_free,
        swap_used: info.swap_total.saturating_sub(info.swap_free),
        huge_pages,
        pressure,
        numa_nodes,
        zram_devices,
        modules,
    }
}

#[cfg(test)]
mod tests {
    use super::MemInfo;

    #[test]
    fn parses_meminfo_and_huge_pages() {
        let info = MemInfo::parse(
            "MemTotal:       1000 kB\n\
             MemFree:         100 kB\n\
             MemAvailable:    700 kB\n\
             Buffers:          10 kB\n\
             Cached:           20 kB\n\
             Shmem:             5 kB\n\
             SReclaimable:     15 kB\n\
             SwapTotal:       200 kB\n\
             SwapFree:        150 kB\n\
             HugePages_Total:   2\n\
             HugePages_Free:    1\n\
             HugePages_Rsvd:    0\n\
             HugePages_Surp:    0\n\
             Hugepagesize:   2048 kB\n",
        );
        assert_eq!(info.total, 1_024_000);
        assert_eq!(info.available, Some(716_800));
        assert_eq!(info.swap_total, 204_800);
        assert_eq!(info.huge_total, Some(2));
        assert_eq!(info.huge_size, Some(2_097_152));
    }

    #[test]
    fn falls_back_when_mem_available_is_missing() {
        let info = MemInfo::parse(
            "MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 10 kB\nCached: 20 kB\nShmem: 5 kB\nSReclaimable: 15 kB\n",
        );
        let available = info.available.unwrap_or_else(|| {
            info.free
                .saturating_add(info.buffers)
                .saturating_add(info.cached)
                .saturating_add(info.slab_reclaimable)
                .saturating_sub(info.shared)
        });
        assert_eq!(available, 143_360);
    }
}
