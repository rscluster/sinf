use std::fs;

use crate::NumaNode;

use super::read;
use crate::sys::utils::parse_cpu_list;

pub(super) fn nodes() -> Vec<NumaNode> {
    let Ok(entries) = fs::read_dir("/sys/devices/system/node") else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|name| name.strip_prefix("node"))
            .and_then(|id| id.parse::<u32>().ok())
        else {
            continue;
        };
        let mut total = 0;
        let mut free = 0;
        if let Some(content) = read(entry.path().join("meminfo")) {
            for line in content.lines() {
                let mut parts = line.split_whitespace();
                let (Some(_node), Some(_node_id), Some(key), Some(value)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                let Ok(value) = value.parse::<u64>() else {
                    continue;
                };
                match key {
                    "MemTotal:" => total = value.saturating_mul(1_024),
                    "MemFree:" => free = value.saturating_mul(1_024),
                    _ => {}
                }
            }
        }
        let cpus = read(entry.path().join("cpulist"))
            .map(|list| parse_cpu_list(&list))
            .unwrap_or_default();
        nodes.push(NumaNode {
            id,
            total,
            free,
            used: total.saturating_sub(free),
            cpus,
        });
    }
    nodes.sort_unstable_by_key(|node| node.id);
    nodes
}
