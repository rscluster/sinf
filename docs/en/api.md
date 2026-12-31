# API reference

`sinf` exposes one public module per domain. Each module is enabled by its
Cargo feature and can be used independently. The full rustdoc is the method
reference; this page summarizes the public surface and the common patterns.

## Modules

| Module | Feature | Main types |
|---|---|---|
| `sinf::hardware` | `hardware` | `Hardware`, `HardwareRefreshKind`, `Bios`, `Board`, `Chassis`, `MemoryDevice`, `NetworkDevice`, `NetworkBusType`, `UsbNetworkInfo`, `PciDevice`, `UsbDevice`, `Battery`, `PowerSupply`, `PowerSupplyKind`, `Sensor`, `SensorKind`, `Display`, `StorageDevice` |
| `sinf::system` | `system` | `System`, `Process`, `Cpu`, `CpuCache`, `CpuCore`, `CpuDetails`, `CpuSocket`, `CpuState`, `HugePages`, `MemoryDetails`, `MemoryModule`, `MemoryPressure`, `NumaNode`, `Pressure`, `ZramDevice`, `Motherboard`, `Product`, `Pid`, `RefreshKind`, `CpuRefreshKind`, `MemoryRefreshKind`, `ProcessRefreshKind`, `ProcessesToUpdate`, `UpdateKind`, `ProcessStatus`, `Signal`, `LoadAvg`, `CGroupLimits`, `CGroupDetails`, `CGroupMemory`, `CGroupCpu`, `CGroupPids`, `CGroupIo`, `ProcessLimit`, `ProcessLimits`, `ProcessCapabilities`, `VirtualizationInfo`, `KillError`, `ThreadKind`, `ProcessIo`, `ProcessNamespace`, `ProcessNetwork` |
| `sinf::disk` | `disk` | `Disk`, `Disks`, `DiskKind`, `DiskRefreshKind`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage` |
| `sinf::component` | `component` | `Component`, `Components` |
| `sinf::gpu` | `gpu` | `Gpu`, `Gpus`, `PCI` |
| `sinf::network` | `network` | `Networks`, `NetworkData`, `MacAddr`, `IpNetwork`, `InterfaceOperationalState`, `LinkDuplex`, `Neighbor`, `NeighborState`, `Route`, `Connection`, `WirelessInfo` |
| `sinf::user` | `user` | `User`, `Users`, `Group`, `Groups` |
| `sinf::common` | shared | `DiskUsage`, `Uid`, `Gid` |
| `sinf::prelude` | shared | Convenience re-exports |
| `sinf::Error` | shared | Error type |


## Source layout

| Public module | Source |
|---|---|
| `sinf::system` | `src/system/` |
| `sinf::disk` | `src/disk/` |
| `sinf::component` | `src/component/` |
| `sinf::gpu` | `src/gpu/` |
| `sinf::network` | `src/network/` |
| `sinf::user` | `src/user/` |
| `sinf::hardware` | `src/hardware/` |
| `sinf::common` | `src/common/` |
| `sinf::prelude` | `src/prelude.rs` |
| `sinf::fuzzing` | hidden for `fuzz/` |

The public modules are wired in `src/lib.rs`. They use `#![forbid(unsafe_code)]`;
OS access is behind the safe boundary described in
[structural conventions](structure.md#ffi-safety-boundary).

## Error handling

Fallible constructors return `Result<T, sinf::Error>`. Refresh methods return
`()` or a count, as documented on each method; when a backend refresh fails, the
previous snapshot is kept instead of panicking.

- `Error::Unsupported`: the target or feature cannot provide the information.
- `Error::Io`: an I/O error happened while reading the underlying source.
- `Error::Other`: any other backend error.

## Hardware inventory

`Hardware::new()` returns a snapshot with firmware (BIOS/board/chassis and
SMBIOS memory modules, including empty slots via `MemoryDevice::is_populated`),
PCI devices (link speed/width, NUMA node and IOMMU group on Linux/Android),
USB devices, batteries, all power supplies (`PowerSupply`/`PowerSupplyKind`),
sensors (`Sensor`/`SensorKind` with `min`/`max`/`critical`/`alarm`, humidity,
energy and read-only PWM where exposed), displays and physical storage devices.
`Hardware::refresh()` reloads it. `Hardware::new_with_specifics(HardwareRefreshKind)` loads only the selected sections: start from `HardwareRefreshKind::nothing()` or `everything()` and use `with_firmware`, `with_memory_devices`, `with_network_devices`, `with_pci_devices`, `with_usb_devices`, `with_power_supplies`, `with_sensors`, `with_displays` and `with_storage_devices` (each has a `without_*` counterpart and a getter). Linux, Android and macOS run only the selected loaders; Windows and stub backends delegate to the full `Hardware::new()`. Network devices include `bus_type`, `is_wireless` and, for USB interfaces, the correlated `UsbNetworkInfo` (vendor/product/serial) without adding non-network USB devices to the list.

Hardware inventory is implemented by the Linux backend on Linux and Android
through sysfs/procfs, by the Windows backend through SMBIOS, SetupAPI and Win32
(including battery-class power supplies, ACPI thermal trip points, PCIe link
properties and NUMA node), and partially by the macOS backend through IOKit.ps
(power supplies and batteries) and the SMC/HID component backend (temperature
sensors). Android support is best effort because DMI, EDID and hwmon sources are
often absent. Windows leaves firmware sections empty when the hypervisor omits
them (for example, `board` when SMBIOS type 2 is missing); macOS leaves
firmware, PCI, USB, display and storage sections empty. iOS, FreeBSD and NetBSD
return `Error::Unsupported`. Missing permissions or drivers produce empty fields
or lists, not hard failures.

## System

`System` owns the refreshable system state. Keep one instance alive instead of
rebuilding it:

```rust
use sinf::system::{RefreshKind, System};

let mut sys = System::new_with_specifics(RefreshKind::everything())?;
sys.refresh_all();
```

Key groups of methods:

- Construction: `new`, `new_all`, `new_with_specifics`.
- Refresh: `refresh_all`, `refresh_specifics`, `refresh_memory_specifics`,
  `refresh_cpu_*`, `refresh_processes*`.
- Processes: `processes`, `process`, `processes_by_name`,
  `processes_by_exact_name`, `open_files_lists`, `process_network_usages`.
- CPU: `cpus`, `global_cpu_usage`.
- Memory: `total_memory`, `free_memory`, `available_memory`, `used_memory`,
  `total_swap`, `free_swap`, `used_swap`, `cgroup_limits`, `cgroup_details`.
- Static information: `name`, `kernel_version`, `os_version`,
  `long_os_version`, `distribution_id`, `distribution_id_like`,
  `kernel_long_version`, `host_name`, `cpu_arch`, `uptime`, `boot_time`,
  `load_average`, `physical_core_count`, `open_files_limit`, `virtualization`.

`Process` exposes the process identity, command line, executable, cwd, root,
environment, memory, CPU, disk usage, status, user/group IDs, tasks and signal
operations. Tasks (threads) are excluded by default; enable them with
`ProcessRefreshKind::with_tasks()`. `Cpu` exposes name, brand, vendor, frequency and usage.

On Linux and Android, `Process` also exposes `open_files_list`, `priority`,
`nice`, `affinity`, `io`, `namespaces`, `security_context`, `socket_inodes`,
`network_usage`, `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`,
`oom_score`, `oom_score_adj`, `supplementary_groups`, `thread_count`,
`cgroup_path` and `cgroup`. Windows implements `open_files_list` (handle
enumeration; each call walks the system-wide handle table, so prefer the batch
`System::open_files_lists(&pids)` for several processes), `priority`, an
approximate `nice`, `affinity`, `io`, `security_context` (token integrity
level), `network_usage`, `supplementary_groups` (token group SIDs) and
`thread_count` (Toolhelp); `namespaces`, `socket_inodes`, the resource-limit/
security fields and cgroup methods return `None`. On Windows `tasks()` scans
the system thread list per PID (`thread_count()` is cheap), `status()` reports
`Run` for every process and `start_time()` is `0` when the process cannot be
opened. `System::open_files_lists(&pids)` returns the open files of several
processes from one handle-table snapshot on Windows (omitting processes it
cannot open) and delegates to `Process::open_files_list` per PID on Linux and
Android. macOS implements `thread_count` from
`proc_taskinfo.pti_threadnum`; its other process extensions return `None`.
`network_usage` is TCP-only: Linux/Android read `TCP_INFO`; Windows uses TCP
extended statistics, where enabling byte collection normally requires
administrator privileges (`tcp_sockets` is still populated).
`System::process_network_usages(&pids)` is the batch form: Linux/Android dump
the TCP socket table once for all requested PIDs, while Windows queries each
process through `Process::network_usage` and other platforms return an empty
map, omitting missing/unavailable processes. UDP and Unix socket
traffic are not included. `tasks` is available on Linux, Android, Windows,
macOS, FreeBSD and NetBSD; on macOS tasks are the 64-bit thread IDs reported by
`PROC_PIDLISTTHREADS` (`Pid` is `u64` on that target). `thread_kind` is only
meaningful on Linux and Android, where tasks are exposed as thread processes.

Refresh kinds select what is refreshed. Start at `nothing` and add only what is
needed; `everything` refreshes all supported fields.

### Extended memory information

`System::memory_details()` returns a `MemoryDetails` snapshot with buffers,
page cache, shared memory, reclaimable slab, huge pages, pressure stall
information, NUMA nodes, zram devices and EDAC memory modules.

This extended snapshot is read from `/proc` and `/sys` on Linux and Android.
Windows fills the basic totals and `cached` from `PERFORMANCE_INFORMATION`; the
remaining extended fields stay zero or empty. Other platforms return the basic
totals and empty extended collections.

### Extended CPU information

`System::cpu_details()` returns `CpuDetails` with flags, socket/core topology,
cache levels, per-CPU governors and frequency ranges, temperature and package
power.

The extended snapshot is read from `/proc/cpuinfo` and `/sys` on Linux and
Android. Per-CPU temperatures are mapped from `coretemp`/PECI labels when the
driver exposes them; package power uses RAPL or hwmon. On Windows CPU usage is
sampled from `NtQuerySystemInformation(SystemProcessorPerformanceInformation)`
per-processor deltas (the first usage refresh records the baseline), so no PDH
query is created; `cpu_details()` runs the power-scheme/frequency queries and,
with the `component` feature, the WMI thermal-zone probe (about 10 ms per call).
Windows reads CPUID,
`GetLogicalProcessorInformationEx` and `CallNtPowerInformation`, CPU
vendor/model/family/stepping and microcode, and optionally the ACPI thermal-zone
temperature; per-CPU temperature and package power remain `None`. macOS fills
`vendor_id`/`model_name` from sysctl plus family/model/stepping/microcode when
exposed (Intel Macs); flags, topology, caches and temperatures remain
empty/`None`. Other platforms return the per-CPU list built from the basic CPU
data with the remaining extended fields empty.

### Cgroups and virtualization

`System::cgroup_details()` and `Process::cgroup()` return `CGroupDetails` with
the hierarchy version, path, controllers, `CGroupMemory`, `CGroupCpu`,
`CGroupPids`, `CGroupIo` and `MemoryPressure`. Cgroup v2 is fully supported on
Linux/Android; v1 is best effort for memory, CPU and pids. Fields that are
unavailable or unlimited are `None`; other platforms return `None`.

`System::virtualization()` returns `VirtualizationInfo` with optional
`hypervisor` and `container` names. Detection is best-effort on Linux/Android
from DMI strings, marker files and cgroup paths, and on Windows from
firmware/registry strings, CPUID and environment markers; macOS checks
`sysctl kern.hv_vmm_present`. No external commands, daemons or sockets are used.
Other platforms return `None` fields.

## Collections

`Disks`, `Components`, `Gpus`, `Users`, `Groups` and `Networks` follow the same
shape:

- `new()` creates an empty collection.
- `new_with_refreshed_list()` creates and refreshes it.
- `Networks::new_with_refreshed_addresses()` and `Gpus::new_with_refreshed_names()` create address-only and name-only snapshots (see their sections).
- `Gpus::new_with_refreshed_list_without_vulkan()` creates a Linux/Android GPU list without Vulkan (names + AMD sysfs/NVIDIA NVML where available).
- `Components::refresh_temperatures()` refreshes temperatures of listed components without rescanning sysfs.
- `refresh(...)` updates it.
- They implement `Deref` to a slice (or map for `Networks`) and
  `IntoIterator` for `&` and `&mut` where applicable.
- `From<Collection> for Vec<T>` is available on most of them.

```rust
use sinf::disk::Disks;

let disks = Disks::new_with_refreshed_list()?;
for disk in &disks {
    println!("{:?}", disk.name());
}
```

## Disks

`Disk` exposes `kind`, `id`, `name`, `file_system`, `mount_point`,
`total_space`, `available_space`, `is_removable`, `is_read_only`, `usage`,
`refresh` and `refresh_specifics`.

`DiskRefreshKind` selects `kind`, `storage`, `io_usage` and `network`, plus
`fast_storage` (opt-in macOS-only faster `storage` query; ignored elsewhere and
disabled by `default()`/`everything()`). Network mounts are excluded by default;
enabling `network` can hang on Linux with hard CIFS/NFS mounts.

On Linux, Android and Windows, `Disk::partitions`, `Disk::health`,
`Disk::mount_options` and `Disk::io` add partition lists, health and identity
data, mount options and full block-device I/O counters. `Disks::partitions()`
returns all partitions. `Disk::health` combines sysfs data with native SMART
reads (NVMe Get Log Page or ATA SMART READ DATA) when permissions allow; Windows
uses `IOCTL_STORAGE_QUERY_PROPERTY`, ATA SMART predict-failure data or the NVMe
health log. SMART reads normally require root or equivalent raw-device access;
without it, only the sysfs-derived fields are filled. `Disk::inodes` remains a
Linux/Android-only field. These methods return empty values or `None` on other
platforms.

## Network

`Networks` is a map from interface name (`OsString`) to `NetworkData`.
`NetworkData` exposes byte/packet/error counters, `mac_address`,
`ip_networks`, `mtu`, `transmit_link_speed`, `receive_link_speed` and
`operational_state`. Delta counters (`received`, `transmitted`, ...) require
two refreshes; total counters (`total_received`, ...) are accumulated. `Networks::new_with_refreshed_addresses()` returns interface names,
MAC addresses and IP networks without link counters or wireless details; on
Linux and Android it uses a single `getifaddrs` pass, and other platforms fall
back to `new_with_refreshed_list()`.

`MacAddr` and `IpNetwork` parse from strings and implement `Display`.
`InterfaceOperationalState` mirrors the RFC 2863 interface states; `LinkDuplex`
reports `Full` or `Half` where the platform exposes duplex mode.

On Linux, Android and Windows, `Networks::routes`, `Networks::dns_servers`,
`Networks::connections` and `Networks::neighbors` expose IPv4/IPv6 routes,
configured DNS servers, open TCP/UDP sockets and ARP/NDP neighbours (Linux/Android
also list Unix sockets). macOS implements `Networks::neighbors` through
`NET_RT_FLAGS`/`RTF_LLINFO` route messages (resolved entries map to `Reachable`,
entries without a MAC to `Incomplete`, router flag from `RTF_ROUTER`).
`NetworkData` also exposes `duplex`, `carrier`, `carrier_changes` and
dropped/multicast/collision/FIFO counters; Windows fills `carrier` and the
dropped counters from `MIB_IF_ROW2` and leaves the rest `None`/`0`; macOS fills
`carrier` from `IFF_RUNNING`, drops/multicast/collisions from `if_data64` and
leaves `duplex`/`carrier_changes` `None` and FIFO errors `0`.
`NetworkData::wireless` returns SSID, signal, quality and frequency through
nl80211/wireless extensions on Linux/Android and the WLAN API on Windows.
Windows has no socket inodes or numeric UIDs, so `inode` is `0` and `uid` is
`None`. Other platforms return empty collections or `None`.
`Networks::routes_cached()` and `Networks::dns_servers_cached()` cache the first
result after each `refresh()`: on Windows they avoid repeating the routing and
DNS queries (`dns_servers()` costs a few milliseconds per call there); other
platforms behave like `routes()` and `dns_servers()`.

## Users and groups

`Users` and `Groups` list the local user/group database. `User` and `Group`
expose `id` and `name`; `User` also exposes `group_id` (an `Option`, since a
primary group may not be available) and `groups()`.
`Users::get_user_by_id` resolves a process UID when the user database is
loaded. `Uid` and `Gid` live in `sinf::common` and implement `Deref`, `FromStr`
and `TryFrom<usize>` where the platform supports it. On Windows both wrap a
security identifier (SID); `Group::id` is the group SID and `User::group_id`
returns `Some(SID)` when the primary group can be resolved.

## Components and GPUs

`Component` exposes `temperature`, `max`, `critical`, `label`, `id` and
`refresh`. Values can be `None` when the platform or driver does not expose the
sensor.

`Gpu` exposes `pci`, `vendor`, `model`, `usage`, `total_memory` and
`used_memory`. `Gpus::new_with_refreshed_names()` fills only vendor and model
names (usage and memory stay `None`); on Linux and Android it resolves
display-class PCI devices and `pci.ids` names without NVML/Vulkan
initialization, on Windows it lists DXGI adapters without creating the PDH
GPU-engine query (created lazily by the first full refresh; `Gpus::new()` does
not create it either), and other platforms fall back to
`new_with_refreshed_list()`.
`Gpus::new_with_refreshed_list_without_vulkan()` is an additive Linux/Android
constructor that keeps names plus AMD sysfs and NVIDIA NVML data without ever
loading Vulkan; GPUs requiring Vulkan keep their name and leave usage/memory as
`None`. Its `refresh()` stays in no-Vulkan mode. Other backends fall back to
`new_with_refreshed_list()`. On Windows `Component`/`Components` refresh
re-probes the ACPI thermal zone through WMI on every call (including when the
list is empty), so a slower refresh cadence is reasonable there.
GPU support depends on the platform and drivers; Apple M-series
GPUs use a synthetic PCI address. Vendor names come from the embedded
[PCI vendor ID table](reference/pci-vendor-ids.md).

## serde

With the `serde` feature, live snapshots implement `Serialize` and value types
implement both `Serialize` and `Deserialize`. See [serde support](serde.md) for
the stable field names, identifier representation and privacy notes.

## Threading

Snapshot types are `Send` and `Sync` on the supported targets, but platform
opaque state can impose extra bounds. The `multithread` feature enables parallel
refreshes with `rayon` on every backend, including Windows. Otherwise refreshes
run sequentially. The feature also parallelizes extended CPU, network, hardware
inventory and partition collection when the backend exposes independent work and
the workload is large enough; small collectors stay sequential to avoid thread
overhead. CPU and process usage require at least `MINIMUM_CPU_UPDATE_INTERVAL`
between reads; Linux/Android/macOS callers can override that floor for CPU usage with
`CpuRefreshKind::with_min_interval(Duration)` (default unchanged).

## Platform support

| Platform | Backend |
|---|---|
| Linux / Android / Raspberry Pi | `platform/linux` |
| FreeBSD | `platform/freebsd` |
| NetBSD | `platform/netbsd` |
| macOS / iOS | `platform/apple` |
| Windows | `platform/windows` |


See [features.md](features.md) for the feature matrix and
[structure.md](structure.md) for the code organization.
