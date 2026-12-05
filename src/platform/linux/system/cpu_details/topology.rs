use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use crate::sys::utils::parse_cpu_list;
use crate::{CpuCache, CpuCore, CpuSocket};

use super::parallel;
use super::read_trim;

fn parse_size_bytes(value: &str) -> Option<u64> {
    let value = value.trim();
    let (number, factor) = match value.as_bytes().last().copied() {
        Some(b'K') | Some(b'k') => (&value[..value.len() - 1], 1_024),
        Some(b'M') | Some(b'm') => (&value[..value.len() - 1], 1_024 * 1_024),
        Some(b'G') | Some(b'g') => (&value[..value.len() - 1], 1_024 * 1_024 * 1_024),
        _ => (value, 1),
    };
    number.parse::<u64>().ok().map(|value| value * factor)
}

struct CacheEntry {
    level: u8,
    kind: String,
    shared_cpus: Vec<usize>,
    path: PathBuf,
}

struct CpuTopology {
    socket_id: u32,
    core_id: u32,
    caches: Vec<CacheEntry>,
}

fn cpu_topology(index: usize) -> CpuTopology {
    let base = PathBuf::from(format!("/sys/devices/system/cpu/cpu{index}"));
    let socket_id = read_trim(base.join("topology/physical_package_id"))
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let core_id = read_trim(base.join("topology/core_id"))
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut caches = Vec::new();
    if let Ok(entries) = fs::read_dir(base.join("cache")) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(level) = read_trim(path.join("level")).and_then(|value| value.parse().ok())
            else {
                continue;
            };
            let kind = read_trim(path.join("type")).unwrap_or_else(|| "Unknown".to_owned());
            let shared_cpus = read_trim(path.join("shared_cpu_list"))
                .map(|list| parse_cpu_list(&list))
                .filter(|cpus| !cpus.is_empty())
                .unwrap_or_else(|| vec![index]);
            caches.push(CacheEntry {
                level,
                kind,
                shared_cpus,
                path,
            });
        }
    }
    CpuTopology {
        socket_id,
        core_id,
        caches,
    }
}

pub(super) fn topology_and_caches(indices: &[usize]) -> (Vec<CpuSocket>, Vec<CpuCache>) {
    let topologies = parallel::map(indices, |index| cpu_topology(*index));
    let mut sockets: BTreeMap<u32, BTreeMap<u32, Vec<usize>>> = BTreeMap::new();
    let mut caches = Vec::new();
    let mut seen = HashSet::new();

    for (index, topology) in indices.iter().copied().zip(topologies) {
        sockets
            .entry(topology.socket_id)
            .or_default()
            .entry(topology.core_id)
            .or_default()
            .push(index);

        for cache in topology.caches {
            let key = (cache.level, cache.kind.clone(), cache.shared_cpus.clone());
            if seen.contains(&key) {
                continue;
            }
            let Some(size_bytes) =
                read_trim(cache.path.join("size")).and_then(|value| parse_size_bytes(&value))
            else {
                continue;
            };
            seen.insert(key);
            caches.push(CpuCache {
                level: cache.level,
                kind: cache.kind,
                size_bytes,
                shared_cpus: cache.shared_cpus,
            });
        }
    }

    let sockets = sockets
        .into_iter()
        .map(|(id, cores)| CpuSocket {
            id,
            cores: cores
                .into_iter()
                .map(|(id, cpus)| CpuCore { id, cpus })
                .collect(),
        })
        .collect();
    (sockets, caches)
}
