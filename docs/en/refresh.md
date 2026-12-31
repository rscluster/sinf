# Refresh model

Most values are computed from the difference between two reads. Always keep the
same `System` instance and call a refresh method before reading data.

```rust
use sinf::system::System;

let mut sys = System::new_all().unwrap();
sys.refresh_all();
println!("used memory: {}", sys.used_memory());
```

## Main refresh methods

| Method | Refreshes |
|---|---|
| `refresh_all` | Everything enabled. |
| `refresh_memory` / `refresh_memory_specifics` | RAM and swap. |
| `refresh_cpu_usage` / `refresh_cpu_all` / `refresh_cpu_specifics` | CPU usage and list. |
| `refresh_processes` / `refresh_processes_specifics` | Process list. |
| `refresh_specifics` | Domains chosen with `RefreshKind`. |

Disks, networks and components expose their own `refresh` methods.

## Minimum CPU interval

CPU usage needs two samples. Wait at least `MINIMUM_CPU_UPDATE_INTERVAL`
between reads:

```rust
use sinf::system::System;

let mut sys = System::new().unwrap();
loop {
    sys.refresh_cpu_usage();
    std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
}
```

The value differs per OS (for example 200 ms on Linux).

`CpuRefreshKind` also accepts an opt-in `min_interval` override on Linux,
Android and macOS (`with_min_interval(Duration)` / `without_min_interval()`); the default
is unchanged. Use `Duration::ZERO` to force an update, or a short interval when
the caller controls sampling:

```rust
use std::time::Duration;
use sinf::system::{CpuRefreshKind, System};

let mut sys = System::new().unwrap();
sys.refresh_cpu_specifics(
    CpuRefreshKind::nothing()
        .with_usage()
        .with_min_interval(Duration::from_millis(25)),
);
```

Other backends currently keep their platform default. On macOS the override also
lowers the process CPU sampling floor. The caller is responsible for choosing an
interval large enough for a meaningful CPU usage delta.

## macOS fast disk storage

On macOS, `DiskRefreshKind::nothing().with_storage().with_fast_storage()` skips
the expensive important-usage capacity query and reads plain available capacity;
see the disk snippet for details. The default and `everything()` stay exact.

## Selective snapshots

`Hardware::new_with_specifics(HardwareRefreshKind)` loads only the selected
inventory sections. `Networks::new_with_refreshed_addresses()` returns interface
names, MAC addresses and IP networks without counters or wireless details, and
`Gpus::new_with_refreshed_names()` returns vendor/model names without usage or
memory. Linux and Android use the optimized paths, macOS honors the selective
hardware loaders, and other backends fall back to the full constructors.

`Gpus::new_with_refreshed_list_without_vulkan()` is an opt-in Linux/Android
variant that combines names with AMD sysfs data and NVIDIA NVML data when
available without loading the Vulkan library; GPUs that would require Vulkan
keep their names with `None` usage and memory. `Components::refresh_temperatures()`
refreshes only the temperatures of already listed components without rescanning
sysfs, and `System::process_network_usages(&pids)` is the batch form of
`Process::network_usage()` (one Linux/Android TCP socket dump for all PIDs).
