use std::path::Path;

use crate::sys::utils::get_all_utf8_data;
use crate::{
    CGroupCpu, CGroupDetails, CGroupIo, CGroupMemory, CGroupPids, MemoryPressure, Pressure,
};

use super::limits::read_table_key;
use super::parse::{
    cgroup_base_for_path, get_cgroup_mounts, get_cgroup_path, normalize_display_cgroup_path,
    parse_cgroup_mounts_for_controller, parse_cgroup_v1_entries,
};
use super::types::{CGroupBase, CGroupMounts, CGroupPath};

/// Values at or above this threshold are treated as cgroup v1 unlimited limits.
///
/// On 64-bit Linux the kernel reports an unlimited v1 limit as
/// `9223372036854771712` (page-aligned `LONG_MAX`), but older or custom kernels
/// may use other values near `i64::MAX`.
const V1_UNLIMITED_THRESHOLD: u64 = 1 << 62;

pub(crate) fn details_for_system() -> Option<CGroupDetails> {
    details_for_process(Path::new("/proc/self"))
}

pub(crate) fn details_for_process(proc_path: &Path) -> Option<CGroupDetails> {
    let cgroup_path = get_cgroup_path(&proc_path.join("cgroup"))?;
    let cgroup_mounts = get_cgroup_mounts(&proc_path.join("mountinfo"))?;
    details_for_process_with_context(proc_path, &cgroup_path, &cgroup_mounts)
}

pub(super) fn details_for_process_with_context(
    proc_path: &Path,
    cgroup_path: &CGroupPath,
    cgroup_mounts: &CGroupMounts,
) -> Option<CGroupDetails> {
    if let Some(v2_path) = &cgroup_path.v2
        && let Some(base) = cgroup_base_for_path(v2_path, &cgroup_mounts.v2)
    {
        return Some(v2_details(&base, v2_path));
    }

    let v1_path = cgroup_path.v1_memory.as_ref()?;
    let base = cgroup_base_for_path(v1_path, &cgroup_mounts.v1_memory)?;
    Some(v1_details(proc_path, v1_path, &base.base))
}

fn read_text(path: &Path) -> Option<String> {
    get_all_utf8_data(path, 16_635).ok()
}

fn read_u64_value(path: &Path) -> Option<u64> {
    read_text(path)?.trim().parse().ok()
}

fn read_max_u64(path: &Path) -> Option<u64> {
    let content = read_text(path)?;
    let content = content.trim();
    if content == "max" {
        None
    } else {
        content.parse().ok()
    }
}

fn read_v1_limit(path: &Path) -> Option<u64> {
    let value = read_u64_value(path)?;
    (value < V1_UNLIMITED_THRESHOLD).then_some(value)
}

fn parse_pressure(content: &str) -> Option<Pressure> {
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

fn pressure_from_dir(dir: &Path, name: &str) -> Option<Pressure> {
    read_text(&dir.join(name)).and_then(|content| parse_pressure(&content))
}

fn parse_cpu_max(content: &str) -> (Option<u64>, Option<u64>) {
    let mut fields = content.split_whitespace();
    let quota = match fields.next() {
        Some("max") => None,
        Some(value) => value.parse().ok(),
        None => None,
    };
    let period = fields.next().and_then(|value| value.parse().ok());
    (quota, period)
}

fn parse_io_stat(content: &str) -> Option<CGroupIo> {
    fn add(slot: &mut Option<u64>, value: u64) {
        *slot = Some(slot.unwrap_or(0).saturating_add(value));
    }

    let mut io = CGroupIo::default();
    for line in content.lines() {
        for field in line.split_whitespace() {
            let Some((key, value)) = field.split_once('=') else {
                continue;
            };
            let Ok(value) = value.parse::<u64>() else {
                continue;
            };
            match key {
                "rbytes" => add(&mut io.read_bytes, value),
                "wbytes" => add(&mut io.write_bytes, value),
                "rios" => add(&mut io.read_iops, value),
                "wios" => add(&mut io.write_iops, value),
                _ => {}
            }
        }
    }

    (io.read_bytes.is_some()
        || io.write_bytes.is_some()
        || io.read_iops.is_some()
        || io.write_iops.is_some())
    .then_some(io)
}

fn any_memory(memory: &CGroupMemory) -> bool {
    memory.limit_bytes.is_some()
        || memory.usage_bytes.is_some()
        || memory.swap_limit_bytes.is_some()
        || memory.swap_usage_bytes.is_some()
        || memory.rss_bytes.is_some()
}

fn any_cpu(cpu: &CGroupCpu) -> bool {
    cpu.weight.is_some()
        || cpu.max_quota_micros.is_some()
        || cpu.period_micros.is_some()
        || cpu.usage_micros.is_some()
}

fn any_pids(pids: &CGroupPids) -> bool {
    pids.current.is_some() || pids.max.is_some()
}

fn v2_memory(dir: &Path) -> Option<CGroupMemory> {
    let memory = CGroupMemory {
        limit_bytes: read_max_u64(&dir.join("memory.max")),
        usage_bytes: read_u64_value(&dir.join("memory.current")),
        swap_limit_bytes: read_max_u64(&dir.join("memory.swap.max")),
        swap_usage_bytes: read_u64_value(&dir.join("memory.swap.current")),
        rss_bytes: read_table_key(&dir.join("memory.stat"), "anon", ' '),
    };
    any_memory(&memory).then_some(memory)
}

fn v2_cpu(dir: &Path) -> Option<CGroupCpu> {
    let (max_quota_micros, period_micros) = read_text(&dir.join("cpu.max"))
        .map(|content| parse_cpu_max(&content))
        .unwrap_or((None, None));
    let cpu = CGroupCpu {
        weight: read_u64_value(&dir.join("cpu.weight")),
        max_quota_micros,
        period_micros,
        usage_micros: read_table_key(&dir.join("cpu.stat"), "usage_usec", ' '),
    };
    any_cpu(&cpu).then_some(cpu)
}

fn v2_pids(dir: &Path) -> Option<CGroupPids> {
    let pids = CGroupPids {
        current: read_u64_value(&dir.join("pids.current")),
        max: read_max_u64(&dir.join("pids.max")),
    };
    any_pids(&pids).then_some(pids)
}

fn v2_io(dir: &Path) -> Option<CGroupIo> {
    read_text(&dir.join("io.stat")).and_then(|content| parse_io_stat(&content))
}

fn v2_details(base: &CGroupBase, logical_path: &Path) -> CGroupDetails {
    let dir = &base.base;
    let controllers = read_text(&dir.join("cgroup.controllers"))
        .map(|content| {
            content
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    CGroupDetails {
        version: 2,
        path: normalize_display_cgroup_path(logical_path),
        controllers,
        memory: v2_memory(dir),
        cpu: v2_cpu(dir),
        pids: v2_pids(dir),
        io: v2_io(dir),
        pressure: MemoryPressure {
            cpu: pressure_from_dir(dir, "cpu.pressure"),
            memory: pressure_from_dir(dir, "memory.pressure"),
            io: pressure_from_dir(dir, "io.pressure"),
        },
    }
}

fn v1_memory(dir: &Path) -> Option<CGroupMemory> {
    let memory = CGroupMemory {
        limit_bytes: read_v1_limit(&dir.join("memory.limit_in_bytes")),
        usage_bytes: read_u64_value(&dir.join("memory.usage_in_bytes")),
        swap_limit_bytes: read_v1_limit(&dir.join("memory.memsw.limit_in_bytes")),
        swap_usage_bytes: read_u64_value(&dir.join("memory.memsw.usage_in_bytes")),
        rss_bytes: read_table_key(&dir.join("memory.stat"), "total_rss", ' '),
    };
    any_memory(&memory).then_some(memory)
}

fn v1_details(proc_path: &Path, logical_path: &Path, memory_dir: &Path) -> CGroupDetails {
    let cgroup_content = read_text(&proc_path.join("cgroup")).unwrap_or_default();
    let entries = parse_cgroup_v1_entries(&cgroup_content);
    let mut controllers = Vec::new();
    for (controller, _) in &entries {
        if !controllers.iter().any(|existing| existing == controller) {
            controllers.push(controller.clone());
        }
    }

    let mountinfo = read_text(&proc_path.join("mountinfo")).unwrap_or_default();
    let resolve = |controller: &str| -> Option<std::path::PathBuf> {
        let path = entries
            .iter()
            .find_map(|(name, path)| (name == controller).then_some(path))?;
        let mounts = parse_cgroup_mounts_for_controller(&mountinfo, controller);
        Some(cgroup_base_for_path(path, &mounts)?.base)
    };

    let cpu_dir = resolve("cpu");
    let acct_dir = resolve("cpuacct").or_else(|| cpu_dir.clone());
    let weight = cpu_dir
        .as_ref()
        .and_then(|dir| read_u64_value(&dir.join("cpu.shares")));
    let max_quota_micros = cpu_dir
        .as_ref()
        .and_then(|dir| read_text(&dir.join("cpu.cfs_quota_us")))
        .and_then(|content| content.trim().parse::<i64>().ok())
        .and_then(|quota| u64::try_from(quota).ok());
    let period_micros = cpu_dir
        .as_ref()
        .and_then(|dir| read_u64_value(&dir.join("cpu.cfs_period_us")));
    let usage_micros = acct_dir
        .as_ref()
        .and_then(|dir| read_u64_value(&dir.join("cpuacct.usage")))
        // cgroup v1 reports `cpuacct.usage` in nanoseconds.
        .map(|nanos| nanos / 1_000);
    let cpu = CGroupCpu {
        weight,
        max_quota_micros,
        period_micros,
        usage_micros,
    };

    let pids_dir = resolve("pids");
    let pids = CGroupPids {
        current: pids_dir
            .as_ref()
            .and_then(|dir| read_u64_value(&dir.join("pids.current"))),
        max: pids_dir
            .as_ref()
            .and_then(|dir| read_max_u64(&dir.join("pids.max"))),
    };

    let io_dir = resolve("io").or_else(|| resolve("blkio"));
    CGroupDetails {
        version: 1,
        path: normalize_display_cgroup_path(logical_path),
        controllers,
        memory: v1_memory(memory_dir),
        cpu: any_cpu(&cpu).then_some(cpu),
        pids: any_pids(&pids).then_some(pids),
        io: None,
        pressure: MemoryPressure {
            cpu: cpu_dir
                .as_ref()
                .and_then(|dir| pressure_from_dir(dir, "cpu.pressure")),
            memory: pressure_from_dir(memory_dir, "memory.pressure"),
            io: io_dir
                .as_ref()
                .and_then(|dir| pressure_from_dir(dir, "io.pressure")),
        },
    }
}
