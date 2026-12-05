use std::fs;
use std::path::PathBuf;

use crate::sys::utils::parse_cpu_list;
use crate::{ProcessIo, ProcessNamespace};

use super::ProcessInner;

impl ProcessInner {
    pub(crate) fn open_files_list(&self) -> Option<Vec<PathBuf>> {
        let entries = fs::read_dir(self.proc_path.join("fd")).ok()?;
        Some(
            entries
                .flatten()
                .filter_map(|entry| fs::read_link(entry.path()).ok())
                .collect(),
        )
    }

    fn stat_values(&self) -> Option<Vec<String>> {
        let content = fs::read_to_string(self.proc_path.join("stat")).ok()?;
        let rest = content.rsplit_once(')')?.1;
        Some(rest.split_whitespace().map(str::to_owned).collect())
    }

    pub(crate) fn priority(&self) -> Option<i32> {
        self.stat_values()?.get(15)?.parse().ok()
    }

    pub(crate) fn nice(&self) -> Option<i32> {
        self.stat_values()?.get(16)?.parse().ok()
    }

    pub(crate) fn affinity(&self) -> Option<Vec<usize>> {
        let status = fs::read_to_string(self.proc_path.join("status")).ok()?;
        let list = status
            .lines()
            .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))?
            .trim();
        Some(parse_cpu_list(list))
    }

    pub(crate) fn io(&self) -> Option<ProcessIo> {
        let content = fs::read_to_string(self.proc_path.join("io")).ok()?;
        let mut io = ProcessIo::default();
        for line in content.lines() {
            let Some((key, value)) = line.split_once(": ") else {
                continue;
            };
            let Ok(value) = value.parse::<u64>() else {
                continue;
            };
            match key {
                "read_bytes" => io.read_bytes = value,
                "write_bytes" => io.write_bytes = value,
                "cancelled_write_bytes" => io.canceled_write_bytes = value,
                "rchar" => io.rchar = value,
                "wchar" => io.wchar = value,
                "syscr" => io.syscr = value,
                "syscw" => io.syscw = value,
                _ => {}
            }
        }
        Some(io)
    }

    pub(crate) fn namespaces(&self) -> Option<Vec<ProcessNamespace>> {
        let entries = fs::read_dir(self.proc_path.join("ns")).ok()?;
        let mut namespaces = Vec::new();
        for entry in entries.flatten() {
            let kind = entry.file_name().to_string_lossy().into_owned();
            let Ok(target) = fs::read_link(entry.path()) else {
                continue;
            };
            let Some(inode) = target
                .to_string_lossy()
                .split_once('[')
                .and_then(|(_, value)| value.strip_suffix(']'))
                .and_then(|value| value.parse::<u64>().ok())
            else {
                continue;
            };
            namespaces.push(ProcessNamespace { kind, inode });
        }
        namespaces.sort_unstable_by(|a, b| a.kind.cmp(&b.kind));
        Some(namespaces)
    }

    pub(crate) fn security_context(&self) -> Option<String> {
        let content = fs::read_to_string(self.proc_path.join("attr/current")).ok()?;
        let content = content.trim_matches(['\0', '\n', '\r', ' ']);
        (!content.is_empty()).then(|| content.to_owned())
    }

    pub(crate) fn socket_inodes(&self) -> Option<Vec<u64>> {
        let entries = fs::read_dir(self.proc_path.join("fd")).ok()?;
        let mut inodes = entries
            .flatten()
            .filter_map(|entry| fs::read_link(entry.path()).ok())
            .filter_map(|target| {
                let target = target.to_string_lossy();
                target
                    .strip_prefix("socket:[")?
                    .strip_suffix(']')?
                    .parse()
                    .ok()
            })
            .collect::<Vec<_>>();
        inodes.sort_unstable();
        inodes.dedup();
        Some(inodes)
    }
}
