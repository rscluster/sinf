use std::collections::HashMap;
use std::ffi::CStr;

use objc2_core_foundation::{CFRetained, CFString};
use objc2_io_kit::{kIODeviceTreePlane, kIOServicePlane};

use crate::sys::ffi::gpu::{dictionary_array, dictionary_number, dictionary_u64};
use crate::sys::ffi::io_kit::{self, IoObject};
use crate::{Pid, Process};

struct Keys {
    accumulated_gpu_time: CFRetained<CFString>,
    app_usage: CFRetained<CFString>,
    io_user: CFRetained<CFString>,
}

impl Keys {
    fn new() -> Self {
        Self {
            accumulated_gpu_time: CFString::from_str("accumulatedGPUTime"),
            app_usage: CFString::from_str("AppUsage"),
            io_user: CFString::from_str("IOUserClientCreator"),
        }
    }
}

pub fn get_processes_gpu_usage(processes: &mut HashMap<Pid, Process>) {
    // A process can disappear from the IORegistry after it stops using the GPU.
    for process in processes.values_mut() {
        process.inner.gpu_usage = None;
    }

    let mut result = HashMap::new();

    let Some(root) = io_kit::registry_root() else {
        sinf_debug!("processes GPU: IORegistryGetRootEntry failed");
        return;
    };

    let keys = Keys::new();

    // If the information is stored inside other "planes", iterate through more of them.
    for plane in [kIODeviceTreePlane, kIOServicePlane] {
        walk_plane(&root, plane, &mut result, &keys);
    }

    if !result.is_empty() {
        let instant = std::time::Instant::now();

        for (pid, gpu_time) in result {
            if let Some(proc) = processes.get_mut(&pid) {
                proc.inner.compute_gpu_usage(gpu_time, instant);
            }
        }
    }
}

fn walk_plane(entry: &IoObject, plane: &CStr, result: &mut HashMap<Pid, u64>, keys: &Keys) {
    inspect(entry, result, keys);

    let Some(iterator) = entry.children(plane) else {
        return;
    };
    for child in iterator {
        walk_plane(&child, plane, result, keys);
    }
}

fn inspect(entry: &IoObject, result: &mut HashMap<Pid, u64>, keys: &Keys) {
    let Some(props) = entry.all_properties() else {
        return;
    };
    let Some(pid) = props.get(&keys.io_user) else {
        return;
    };
    let Some(pid) = pid.downcast::<CFString>().ok().map(|s| s.to_string()) else {
        return;
    };
    let Some(pid) = pid.strip_prefix("pid ") else {
        return;
    };
    let Some(pid) = pid.split(',').next() else {
        return;
    };
    let Ok(pid) = pid.trim().parse::<libc::pid_t>().map(Pid) else {
        return;
    };

    // Implementation for macOS 12.6 and 15.7 (on non-`mac M*`).
    if let Some(gpu_time) = dictionary_u64(&props, &keys.accumulated_gpu_time) {
        if gpu_time != 0 {
            result
                .entry(pid)
                .and_modify(|v| *v += gpu_time)
                .or_insert(gpu_time);
        }
    // For now, every other Mac configuration.
    } else if let Some(array) = dictionary_array(&props, &keys.app_usage) {
        for item in array {
            if let Some(gpu_time) = dictionary_number(&item, &keys.accumulated_gpu_time)
                && gpu_time != 0
            {
                let gpu_time = gpu_time as u64;
                result
                    .entry(pid)
                    .and_modify(|v| *v += gpu_time)
                    .or_insert(gpu_time);
            }
        }
    }
}

#[test]
fn missing_gpu_client_does_not_keep_previous_usage() {
    let pid = Pid::from_u32(u32::MAX);
    let mut process = Process {
        inner: crate::ProcessInner::new_empty(pid),
    };
    process.inner.gpu_usage = Some(17.0);

    let mut processes = HashMap::from([(pid, process)]);
    get_processes_gpu_usage(&mut processes);

    assert_eq!(processes[&pid].gpu_usage(), None);
}
