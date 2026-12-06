use std::collections::HashMap;
use std::time::Instant;

use super::refresh::parse_ascii_checked_u64;
use super::{GpuInfo, ProcDir, ProcessBuffers};
use crate::sys::ffi::process::{self as process_ffi, Dir};
use crate::{Pid, Process, ProcessRefreshKind};

const DRM_MAJOR: u32 = 226; // Devices under `/dev/dri/*`.
const ACCEL_MAJOR: u32 = 261; // Devices under `/dev/accel/*`.

// The `unshare` function can give a thread a different fd table from its parent.
pub(super) fn same_fd_table(pid1: Pid, pid2: Pid) -> bool {
    process_ffi::same_fd_table(pid1.0, pid2.0)
}

// Threads that share their parent's fd table are not refreshed separately, since the result would be a duplicate.
pub(super) fn update_threads_gpu_info(
    proc_list: &mut HashMap<Pid, Process>,
    refresh_kind: ProcessRefreshKind,
    now: Instant,
    buffers: &mut ProcessBuffers,
) {
    // Snapshot the parent information first so that the map is never mutably borrowed
    // twice at the same time.
    let parent_gpu = proc_list
        .iter()
        .filter(|(_, process)| process.inner.updated)
        .map(|(pid, process)| {
            (
                *pid,
                (
                    process.inner.gpu_info.gpu_usage,
                    process.inner.gpu_info.memory,
                ),
            )
        })
        .collect::<HashMap<Pid, (Option<f32>, Option<u64>)>>();

    for p in proc_list.values_mut() {
        let p = &mut p.inner;
        if !p.updated || !p.gpu_info.share_parent_fd_table {
            continue;
        }
        let parent_info = p
            .parent
            .filter(|parent| *parent != p.pid)
            .and_then(|parent| parent_gpu.get(&parent).copied());
        let gpu_info = &mut p.gpu_info;
        if let Some((gpu_usage, memory)) = parent_info {
            if refresh_kind.gpu_usage() {
                gpu_info.gpu_usage = gpu_usage;
            }
            if refresh_kind.gpu_memory() {
                gpu_info.memory = memory;
            }
        } else {
            let path = to_c_string(p.proc_path.clone());
            compute_gpu_usage(
                &mut ProcDir::new(&path),
                gpu_info,
                now,
                refresh_kind,
                buffers,
            );
        }
    }
}

// A future option is to compute total % usage for non-AMD, non-NVIDIA GPUs by summing all process GPU time.
pub(super) fn compute_gpu_usage(
    proc_dir: &mut ProcDir<'_>,
    gpu_info: &mut GpuInfo,
    now: Instant,
    refresh_kind: ProcessRefreshKind,
    buffers: &mut ProcessBuffers,
) {
    use std::io::Read;

    let Some(proc_dir_fd) = proc_dir.dir_fd() else {
        return;
    };
    let Some(fd_dir) = Dir::open_at(proc_dir_fd, c"fd") else {
        return;
    };
    // Most processes have no GPU file descriptor, so `fdinfo` is opened only after one is found.
    let mut fdinfo_dir: Option<Dir> = None;

    let mut total_time: u64 = 0;
    let mut total_memory: u64 = 0;
    let mut found_memory = false;
    if let Some(dir_iter) = fd_dir.entries(&mut buffers.dents) {
        // `drm-pdev` is present only for PCI GPUs.
        let mut gpus: Vec<(Vec<u8>, Option<Vec<u8>>)> = Vec::new();

        for file_name in dir_iter {
            if !matches!(
                fd_dir.char_device_major(file_name),
                Some(DRM_MAJOR | ACCEL_MAJOR)
            ) {
                continue;
            }
            if fdinfo_dir.is_none() {
                let Some(proc_dir_fd) = proc_dir.dir_fd() else {
                    return;
                };
                let Some(dir) = Dir::open_at(proc_dir_fd, c"fdinfo") else {
                    return;
                };
                fdinfo_dir = Some(dir);
            }
            let Some(fdinfo_dir) = fdinfo_dir.as_ref() else {
                continue;
            };
            let Some(mut file) = fdinfo_dir.open_file(file_name) else {
                continue;
            };
            // 4096 is the limit used by htop.
            const BUF_SIZE: usize = 4096;
            let buf = &mut buffers.buf;
            if buf.len() < BUF_SIZE {
                buf.resize(BUF_SIZE, 0);
            }
            // Pass a slice of at most `BUF_SIZE` so no more than necessary is read.
            let Ok(read) = file.read(&mut buf[..BUF_SIZE]) else {
                continue;
            };
            let buf = &buf[..read];
            let mut gpu_id = None;
            let mut pci = None;
            let mut gpu_time: Option<u64> = None;
            let mut gpu_memory: Option<u64> = None;
            // Every key is documented at <https://www.kernel.org/doc/html/latest/gpu/drm-usage-stats.html>.
            for line in buf
                .split(|c| *c == b'\n')
                .filter_map(|line| line.strip_prefix(b"drm-"))
            {
                if line.starts_with(b"client-id:") {
                    if let Some(id) = line.splitn(2, |c| *c == b':').nth(1) {
                        gpu_id = Some(id.trim_ascii().to_vec());
                    }
                } else if line.starts_with(b"pdev:") {
                    if let Some(dev) = line.splitn(2, |c| *c == b':').nth(1) {
                        pci = Some(dev.trim_ascii().to_vec());
                    }
                } else if let Some(line) = line.strip_prefix(b"engine-") {
                    if refresh_kind.gpu_usage()
                        && !line.starts_with(b"capacity-")
                        && let Some(line) = line.strip_suffix(b" ns")
                        && let Some(nb) = line.split(|c| *c == b':').nth(1)
                        && let Some(nb) = parse_ascii_checked_u64(nb.trim_ascii())
                    {
                        *gpu_time.get_or_insert(0) += nb;
                    }
                } else if let Some(line) = line.strip_prefix(b"total-") {
                    #[allow(clippy::collapsible_if)]
                    if refresh_kind.gpu_memory()
                        && let Some(nb) = line.splitn(2, |c| *c == b':').nth(1)
                        && let mut nb = nb
                            .split(|c| *c == b' ' || *c == b'\t')
                            .filter(|s| !s.is_empty())
                        && let Some(value) = nb.next()
                        && let Some(unit) = nb.next()
                        && !unit.is_empty()
                        && let Some(value) = parse_ascii_checked_u64(value.trim_ascii())
                    {
                        gpu_memory = match unit[0] {
                            b'K' | b'k' => Some(value * 1024),
                            b'M' | b'm' => Some(value * 1024 * 1024),
                            b'G' | b'g' => Some(value * 1024 * 1024 * 1024),
                            _ => {
                                eprintln!(
                                    "Unknown GPU memory unit {unit:?} in {:?}",
                                    proc_dir.path
                                );
                                None
                            }
                        };
                    }
                }
            }
            // Fallback for when GPU memory or time was not retrieved.
            if let Some(gpu_id) = gpu_id
                && !gpus
                    .iter()
                    .any(|(s_id, s_pci)| *s_id == gpu_id && *s_pci == pci)
            {
                gpus.push((gpu_id, pci));
                if let Some(gpu_time) = gpu_time {
                    total_time = total_time.saturating_add(gpu_time);
                }
                if let Some(gpu_memory) = gpu_memory {
                    total_memory = total_memory.saturating_add(gpu_memory);
                    found_memory = true;
                }
            }
        }
    }
    if found_memory {
        gpu_info.memory = Some(total_memory);
    } else {
        gpu_info.memory = None;
    }
    if total_time != 0 {
        let elapsed_time = if let Some(last_update) = gpu_info.last_update {
            now.duration_since(last_update).as_millis()
        } else {
            0
        };
        let gpu_time_delta = total_time.saturating_sub(gpu_info.gpu_time);

        if gpu_time_delta == 0 || elapsed_time == 0 {
            gpu_info.gpu_usage = None;
        } else {
            // Convert nanoseconds to milliseconds, hence the `/ 1_000_000.`.
            gpu_info.gpu_usage =
                Some(100. * (gpu_time_delta as f32) / 1_000_000. / (elapsed_time as f32));
        }
        gpu_info.last_update = Some(now);
        gpu_info.gpu_time = total_time;
    } else {
        gpu_info.gpu_usage = Some(0.);
    }
}

use super::refresh::to_c_string;
