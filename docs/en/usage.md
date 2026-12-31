# sinf usage guide

This is the complete, end-to-end guide for using `sinf`. It covers the public
API, the refresh model, optional features and the platform-specific limits. For
a shorter method summary, see the [API reference](api.md); for focused examples,
see the domain snippets linked at the end.

The source of truth is always the code in `src/`.

## Install

```toml
[dependencies]
sinf = "0.1.4"
```

The default features are `system`, `disk`, `component`, `gpu`, `network`,
`user` and `hardware`. To build only what you need:

```toml
[dependencies]
sinf = { version = "0.1.4", default-features = false, features = ["system", "disk"] }
```

| Feature | Default | Adds |
|---|---|---|
| `system` | yes | `System`, CPU, memory, processes (limits, capabilities, cgroups), topology, pressure, process details and virtualization |
| `disk` | yes | Disks, mounts, partitions, health, inodes and I/O |
| `component` | yes | Temperature and component sensors |
| `gpu` | yes | GPU identity, usage and memory |
| `network` | yes | Interfaces, addresses, traffic, link details, neighbours, routes, DNS, sockets and wireless |
| `user` | yes | Local users and groups |
| `hardware` | yes | Firmware, SMBIOS memory slots, PCI/PCIe, USB, power supplies, sensors, displays and storage |
| `serde` | no | `Serialize`/`Deserialize` for supported types |
| `multithread` | no | Parallel refresh and detail collection with `rayon` |
| `apple-sandbox` | no | Avoid Apple-restricted APIs |
| `linux-tmpfs` | no | Include `tmpfs` mount points in the disk list |
| `debug` | no | Extra debug output through `sinf_debug!` |
| `fuzzing` | no | Hidden helpers for the `fuzz/` harness; not public API |

Enable optional features directly:

```toml
[dependencies]
sinf = { version = "0.1.4", features = ["serde", "multithread"] }
```

## Mental model

`sinf` returns typed snapshots:

- `System` owns refreshable CPU, memory and process state.
- `Disks`, `Components`, `Gpus`, `Networks`, `Users` and `Groups` are
  collections with their own constructors and `refresh` methods.
- `Hardware` is a one-shot inventory snapshot with `Hardware::new_with_specifics(HardwareRefreshKind)` for selective sections and `Hardware::refresh` for reloads.
- `Motherboard` and `Product` expose static hardware/product identity.

Fallible constructors return `Result<T, sinf::Error>`:

- `Error::Unsupported`: the target or feature cannot provide the information.
- `Error::Io`: an I/O error happened while reading the underlying source.
- `Error::Other`: any other backend error.

When a refresh fails, the previous snapshot is kept instead of panicking.

## Quick start

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{RefreshKind, System};

let mut sys = System::new_with_specifics(RefreshKind::everything())?;
sys.refresh_all();

println!("{} {}", System::name()?, System::long_os_version()?);
println!("RAM: {} / {} bytes", sys.used_memory(), sys.total_memory());

for (pid, process) in sys.processes() {
    println!("{pid}: {:?}", process.name());
}
# Ok(())
# }
```

Keep one `System` instance alive for the lifetime of your program. Values based
on differences (CPU usage, process CPU usage, network deltas) need two refreshes.

## Refresh model

`RefreshKind` selects what a `System` refreshes. Start from `nothing` and add
only the parts you need, or use `everything`:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System, UpdateKind,
};

let mut sys = System::new_with_specifics(
    RefreshKind::nothing()
        .with_memory(MemoryRefreshKind::everything())
        .with_cpu(CpuRefreshKind::everything())
        .with_processes(
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_cpu()
                .with_disk_usage()
                .with_exe(UpdateKind::OnlyIfNotSet),
        ),
)?;

std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
sys.refresh_processes_specifics(
    ProcessesToUpdate::All,
    true,
    ProcessRefreshKind::nothing().with_tasks(),
);
# Ok(())
# }
```

Important points:

- Each `*RefreshKind` has `nothing()`, `everything()`, `with_*`, `without_*` and
  getters. `UpdateKind` selects `Never`, `Always` or `OnlyIfNotSet` for costly
  fields such as `exe`, `cmd`, `cwd`, `root`, `environ` and `user`.
- `ProcessRefreshKind::everything()` does not enable tasks; add `with_tasks()`
  explicitly. Threads are thread processes on Linux and Android.
- `ProcessesToUpdate::Some(&pids)` refreshes only the listed processes;
  `ProcessesToUpdate::All` refreshes the full list.
- `remove_dead_processes` controls whether entries missing from the latest read
  are removed. With `false`, dead entries remain and report `exists() == false`.
- CPU usage needs two samples. Wait at least
  `sinf::system::MINIMUM_CPU_UPDATE_INTERVAL` between reads.
- `Disks`, `Networks`, `Components`, `Gpus`, `Users` and `Groups` keep their own
  state and expose `refresh(...)`.

## System information

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{LoadAvg, Motherboard, Product, System};

println!("name: {}", System::name()?);
println!("kernel: {} ({})", System::kernel_long_version()?, System::kernel_version()?);
println!("os: {} / {}", System::os_version()?, System::long_os_version()?);
println!("distro: {} like {:?}", System::distribution_id(), System::distribution_id_like());
println!("host: {:?}", System::host_name()?);
println!("arch: {} physical cores: {:?}", System::cpu_arch(), System::physical_core_count()?);
println!("uptime: {} s, boot: {} s", System::uptime()?, System::boot_time()?);
println!("open files limit: {:?}", System::open_files_limit()?);

let LoadAvg { one, five, fifteen } = System::load_average()?;
println!("load: {one:.2} {five:.2} {fifteen:.2}");

let board = Motherboard::new()?;
println!("board: {:?} {:?}", board.name(), board.vendor_name());
println!("product: {}", Product::name()?);
# Ok(())
# }
```

Static methods do not depend on a refreshed `System` instance. `Motherboard`
also exposes `version()`, `serial_number()` and `asset_tag()`; `Product` also
exposes `family()`, `serial_number()`, `stock_keeping_unit()`, `uuid()`,
`version()` and `vendor_name()`.

## Memory

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::System;

let mut sys = System::new_all()?;
sys.refresh_memory();

println!("RAM total={} free={} available={} used={}",
    sys.total_memory(), sys.free_memory(), sys.available_memory(), sys.used_memory());
println!("swap total={} free={} used={}",
    sys.total_swap(), sys.free_swap(), sys.used_swap());

if let Some(limits) = sys.cgroup_limits() {
    println!("cgroup: total={} free={} free_swap={} rss={}",
        limits.total_memory, limits.free_memory, limits.free_swap, limits.rss);
}

let details = sys.memory_details();
println!("buffers={} cached={} shared={} slab_reclaimable={}",
    details.buffers, details.cached, details.shared, details.slab_reclaimable);

if let Some(huge) = details.huge_pages {
    println!("huge pages: total={} free={} reserved={} surplus={} size={} bytes",
        huge.total, huge.free, huge.reserved, huge.surplus, huge.size_bytes);
}

for (label, pressure) in [
    ("cpu", details.pressure.cpu),
    ("memory", details.pressure.memory),
    ("io", details.pressure.io),
] {
    if let Some(p) = pressure {
        println!("{label} pressure: {:.2}/{:.2}/{:.2} total={} us",
            p.avg10, p.avg60, p.avg300, p.total_micros);
    }
}

for node in &details.numa_nodes {
    println!("NUMA {}: total={} free={} used={} cpus={:?}",
        node.id, node.total, node.free, node.used, node.cpus);
}
for zram in &details.zram_devices {
    println!("{}: disk={} orig={} compressed={} memory={} algorithm={:?}",
        zram.name, zram.disksize, zram.orig_data_size, zram.compr_data_size,
        zram.mem_used_total, zram.algorithm);
}
for dimm in &details.modules {
    println!("EDAC {}: location={:?} size={:?} type={:?} corrected={:?} uncorrected={:?}",
        dimm.label.as_deref().unwrap_or("?"), dimm.location, dimm.size_bytes,
        dimm.memory_type, dimm.corrected_errors, dimm.uncorrected_errors);
}
# Ok(())
# }
```

`MemoryDetails` fields are `total`, `free`, `available`, `used`, `buffers`,
`cached`, `shared`, `slab_reclaimable`, `swap_total`, `swap_free`, `swap_used`,
`huge_pages`, `pressure`, `numa_nodes`, `zram_devices` and `modules`. `used`
follows `total - available`. `Pressure` exposes `avg10`, `avg60`, `avg300` and
`total_micros`; `MemoryPressure` exposes optional `cpu`, `memory` and `io`
entries.

The extended snapshot is read from `/proc` and `/sys` on Linux and Android.
Windows fills the basic totals plus `cached` from `PERFORMANCE_INFORMATION`;
buffers, shared memory, PSI, NUMA, zram and EDAC remain zero or empty. Other
platforms return the basic totals with zeroed extended fields and empty
collections.

## Cgroups and virtualization

`System::cgroup_details()` returns `CGroupDetails` for the current process
(`version`, `path`, `controllers`, `memory`, `cpu`, `pids`, `io` and
`pressure`). `Process::cgroup()` returns the same structure for a specific
process. On Linux and Android cgroup v2 is fully supported; cgroup v1 is best
effort for memory, CPU and pids, and v1 I/O accounting is not parsed. Fields
that are unavailable or unlimited are `None`; other platforms return `None`.

`System::virtualization()` returns `VirtualizationInfo { hypervisor,
container }`. Detection is best-effort: Linux/Android uses DMI strings,
marker files and cgroup paths; Windows uses firmware/registry strings, the
CPUID hypervisor signature and environment markers; macOS checks
`sysctl kern.hv_vmm_present`. No external commands, daemons or sockets are
used. Unsupported platforms return `None` fields.

## CPU

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::System;

let mut sys = System::new_all()?;
std::thread::sleep(sinf::system::MINIMUM_CPU_UPDATE_INTERVAL);
sys.refresh_cpu_all();

println!("global: {:.1}%", sys.global_cpu_usage());
for cpu in sys.cpus() {
    println!("{} ({}) vendor={} {} MHz {:.1}%",
        cpu.name(), cpu.brand(), cpu.vendor_id(), cpu.frequency(), cpu.usage());
}

let details = sys.cpu_details();
println!("flags: {:?}", details.flags);
println!("temperature={:?} power={:?}",
    details.temperature_celsius, details.power_watts);

for socket in &details.sockets {
    for core in &socket.cores {
        println!("socket {} core {} cpus {:?}", socket.id, core.id, core.cpus);
    }
}
for cache in &details.caches {
    println!("L{} {} {} bytes shared by {:?}",
        cache.level, cache.kind, cache.size_bytes, cache.shared_cpus);
}
for state in &details.per_cpu {
    println!("cpu {}: governor={:?} min={:?} MHz max={:?} MHz temp={:?} power={:?}",
        state.cpu_index, state.governor, state.min_frequency_mhz,
        state.max_frequency_mhz, state.temperature_celsius, state.power_watts);
}
# Ok(())
# }
```

`Cpu` exposes `name()`, `brand()`, `vendor_id()`, `frequency()` and `usage()`.
`CpuDetails` exposes `flags`, `sockets`, `caches`, `per_cpu`,
`temperature_celsius`, `power_watts`, `vendor_id`, `model_name`, `family`,
`model`, `stepping` and `microcode`; `CpuSocket` exposes `id` and `cores`;
`CpuCore` exposes `id` and `cpus`; `CpuCache` exposes `level`, `kind`,
`size_bytes` and `shared_cpus`; `CpuState` exposes `cpu_index`, `governor`,
`min_frequency_mhz`, `max_frequency_mhz`, `temperature_celsius` and
`power_watts`.

Flags, topology, caches, governors, frequency ranges, per-CPU temperatures and
package power are read from `/proc/cpuinfo` and `/sys` on Linux and Android.
Per-CPU temperatures are mapped from `coretemp`/PECI labels when the driver
exposes them; package power uses RAPL or hwmon. Windows reads CPUID flags,
`GetLogicalProcessorInformationEx` topology/caches, `CallNtPowerInformation`
frequencies, CPU vendor/model identity, family/model/stepping, the microcode
revision from the processor registry key, the active power-scheme name as
`governor`, the scheme's throttle minimum as `min_frequency_mhz`, and, when
available, the ACPI thermal-zone temperature. Per-CPU temperature and package
power remain `None`. macOS fills `vendor_id` and `model_name` from the CPU
sysctl data and family/model/stepping/microcode when the kernel exposes them
(typically Intel Macs); flags, topologies, caches and temperatures remain
empty/`None`. Other platforms return the per-CPU list built from the basic CPU
data, with the remaining extended fields empty.

## Processes

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use std::ffi::OsStr;
use sinf::system::{ProcessRefreshKind, ProcessesToUpdate, System};

let mut sys = System::new();
sys.refresh_processes_specifics(
    ProcessesToUpdate::All,
    true,
    ProcessRefreshKind::everything().with_tasks(),
);

for process in sys.processes_by_name(OsStr::new("rust")) {
    println!("{} {:?} {:?}", process.pid(), process.name(), process.status());
}

if let Some(process) = sys.processes().values().next() {
    println!("cmd={:?} exe={:?} cwd={:?} root={:?}",
        process.cmd(), process.exe(), process.cwd(), process.root());
    println!("parent={:?} session={:?} user={:?} group={:?}",
        process.parent(), process.session_id(), process.user_id(), process.group_id());
    println!("memory={} virtual={} cpu={:.1}% time={} ms",
        process.memory(), process.virtual_memory(),
        process.cpu_usage(), process.accumulated_cpu_time());
    println!("disk={:?} open_files={:?} limit={:?} tasks={:?} thread={:?}",
        process.disk_usage(), process.open_files(), process.open_files_limit(),
        process.tasks(), process.thread_kind());
    if let Some(limits) = process.cgroup_limits() {
        println!("cgroup rss={} total={}", limits.rss, limits.total_memory);
    }
    if let Some(usage) = process.gpu_usage() {
        println!("gpu usage={usage}% memory={:?}", process.gpu_memory());
    }

    // Linux and Android only; `None` when `/proc` access is denied.
    println!("open files: {:?}", process.open_files_list());
    println!("priority={:?} nice={:?} affinity={:?}",
        process.priority(), process.nice(), process.affinity());
    if let Some(io) = process.io() {
        println!("io read={} write={} rchar={} wchar={} syscr={} syscw={} canceled={}",
            io.read_bytes, io.write_bytes, io.rchar, io.wchar,
            io.syscr, io.syscw, io.canceled_write_bytes);
    }
    for namespace in process.namespaces().unwrap_or_default() {
        println!("namespace {} inode={}", namespace.kind, namespace.inode);
    }
    println!("security context: {:?}", process.security_context());
    println!("socket inodes: {:?}", process.socket_inodes());
    if let Some(net) = process.network_usage() {
        println!("tcp: received={} acked={} sockets={}",
            net.received_bytes, net.transmitted_bytes, net.tcp_sockets);
    }
}
# Ok(())
# }
```

`ProcessRefreshKind` has switches for `cpu`, `disk_usage`, `memory`, `user`,
`cwd`, `root`, `environ`, `cmd`, `exe`, `tasks`, `gpu_usage` and `gpu_memory`.
The `user`, `cwd`, `root`, `environ`, `cmd` and `exe` methods take `UpdateKind`;
the rest are boolean. Every switch has a getter and a `without_*` counterpart.
`refresh_processes` uses a reasonable default (memory, CPU, disk usage and
`exe`), while `refresh_processes_specifics` lets you choose exactly what is
read. `gpu_usage()` and `gpu_memory()` are available with the `gpu` feature.

Signals and lifecycle:

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::{Signal, System, SUPPORTED_SIGNALS};

let sys = System::new_all()?;
println!("supported signals: {:?}", SUPPORTED_SIGNALS);

if let Some(process) = sys.processes().values().next() {
    if let Some(sent) = process.kill_with(Signal::Term) {
        println!("signal sent: {sent}");
    }
    match process.kill_and_wait() {
        Ok(status) => println!("exited: {status:?}"),
        Err(error) => println!("could not kill: {error}"),
    }
}
# Ok(())
# }
```

`kill()` sends `Signal::Kill`; `kill_with()` reports `None` when the signal does
not exist on the platform; `kill_and_wait()` and `kill_with_and_wait()` return
`Result<Option<ExitStatus>, KillError>`. `wait()` only waits. `ProcessStatus`,
`ThreadKind`, `KillError` and `Signal` are public enums; `KillError` implements
`Display` and `Error`.

Process extras are primarily Linux and Android, with a native Windows subset:

- `open_files_list()` returns `Option<Vec<PathBuf>>` on Linux/Android and
  Windows (handle enumeration).
- `priority()` and `nice()` return `Option<i32>`; Windows returns the raw
  priority class and an approximate nice value derived from it.
- `affinity()` returns the allowed logical CPUs; Windows uses the current
  processor-group mask.
- `io()` returns `ProcessIo` with `read_bytes`, `write_bytes`,
  `canceled_write_bytes`, `rchar`, `wchar`, `syscr` and `syscw`. Windows fills
  the byte counters from `GetProcessIoCounters`.
- `namespaces()` returns `ProcessNamespace { kind, inode }` entries on
  Linux/Android; Windows returns `None`.
- `security_context()` returns an AppArmor/SELinux-style label on Linux/Android
  and the token integrity level on Windows (`Low`, `Medium`, `High`, ...).
- `socket_inodes()` returns socket inodes on Linux/Android; Windows returns
  `None`.
- `network_usage()` returns `ProcessNetwork { received_bytes,
  transmitted_bytes, tcp_sockets }` on Linux/Android and Windows. Windows uses
  TCP extended statistics; byte collection normally requires administrator
  privileges, while `tcp_sockets` is populated regardless.
- `supplementary_groups()` returns the process's group list on Linux/Android
  and the SIDs of the non-deny-only groups in the process token on Windows.
- `thread_count()` returns the thread count on Linux/Android (from `/proc`),
  Windows (from the Toolhelp process snapshot) and macOS (from
  `proc_taskinfo.pti_threadnum`).
- `limits()`, `capabilities()`, `seccomp_mode()`, `no_new_privs()`,
  `oom_score()`, `oom_score_adj()`, `supplementary_groups()`, `cgroup_path()`
  and `cgroup()` are Linux/Android-only (Windows fills `supplementary_groups()`)
  and return `None` on macOS and other unsupported platforms.

`network_usage()` is **TCP-only**. Linux/Android read `TCP_INFO` from the
IPv4/IPv6 TCP sockets owned by the process; Windows read TCP extended
statistics. UDP and Unix socket traffic are not included.
`transmitted_bytes` is the TCP-acknowledged byte count, not raw wire bytes.
`tasks()` is available on Linux, Android, Windows, macOS, FreeBSD and NetBSD;
tasks are disabled unless `with_tasks()` is used. On Linux and Android, tasks
are exposed as thread processes and `thread_kind()` distinguishes kernel from
userland threads. On macOS, tasks are the 64-bit thread IDs reported by
`PROC_PIDLISTTHREADS` and `Pid` is wide enough (64-bit) to store them. Other
process details are permission-gated by `/proc` and return `None` when
unavailable.

## Disks

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::disk::{DiskRefreshKind, Disks};

let mut disks = Disks::new_with_refreshed_list_specifics(
    DiskRefreshKind::default().without_network(),
)?;

for disk in &disks {
    println!("{:?} {:?} mounted at {:?}: {} / {} bytes",
        disk.name(), disk.kind(), disk.mount_point(),
        disk.available_space(), disk.total_space());
    println!("fs={:?} removable={} read_only={} usage={:?}",
        disk.file_system(), disk.is_removable(), disk.is_read_only(), disk.usage());

    for partition in disk.partitions() {
        println!("  partition {:?} number={:?} size={} mounted={:?} fs={:?}",
            partition.device, partition.number, partition.size_bytes,
            partition.mount_point, partition.file_system);
    }
    if let Some(health) = disk.health() {
        println!("  health={:?} temp={:?} wear={:?} hours={:?} model={:?}",
            health.healthy, health.temperature_celsius, health.wear_level_percent,
            health.power_on_hours, health.model);
    }
    if let Some(inodes) = disk.inodes() {
        println!("  inodes total={} free={} used={}", inodes.total, inodes.free, inodes.used);
    }
    println!("  mount options: {:?}", disk.mount_options());
    if let Some(io) = disk.io() {
        println!("  io read={} write={} read_ops={} write_ops={} time={} ms",
            io.read_bytes, io.write_bytes, io.read_operations,
            io.write_operations, io.io_time_ms);
    }
}

for partition in disks.partitions() {
    println!("all partitions: {:?} ({:?})", partition.device, partition.parent);
}
# Ok(())
# }
```

`Disk` exposes `kind()`, `id()`, `name()`, `file_system()`, `mount_point()`,
`total_space()`, `available_space()`, `is_removable()`, `is_read_only()`,
`usage()`, `refresh()` and `refresh_specifics()`. `DiskUsage` contains
`total_written_bytes`, `written_bytes`, `total_read_bytes` and `read_bytes`.
`Disks` exposes `new()`, `new_with_refreshed_list()`,
`new_with_refreshed_list_specifics()`, `refresh(remove_not_listed_disks)`,
`refresh_specifics(...)` and `partitions()`.

`DiskRefreshKind::default()` enables `kind`, `storage` and `io_usage`, and
leaves `network` and `fast_storage` disabled. `everything()` enables the first
four, not `fast_storage`. Network mounts (CIFS/NFS/autofs) are excluded by
default; enabling `network` can hang on Linux with hard CIFS/NFS mounts. The
`linux-tmpfs` feature includes `tmpfs` mount points.

For a faster capacity query on macOS, opt in with
`DiskRefreshKind::nothing().with_storage().with_fast_storage()` (or call
`with_fast_storage()` on any refresh kind). That path uses
`kCFURLVolumeAvailableCapacityKey` instead of the expensive
`kCFURLVolumeAvailableCapacityForImportantUsageKey`, so `available_space()` is
plain available capacity rather than available-for-important-usage capacity.
Every other field and the default exact path are unchanged; outside macOS the
flag is ignored.

On Linux, Android and Windows, `partitions()` returns `Partition` entries with
`name`, `device`, `parent`, `number`, `start_sector`, `size_bytes`, `read_only`,
`mount_point`, `file_system` and `mount_options`. `health()` returns
`DiskHealth`; `mount_options()` returns strings; `io()` returns `DiskIo`.
Windows derives partitions from the physical-drive layout, health from
`IOCTL_STORAGE_QUERY_PROPERTY`, ATA SMART predict-failure data or the NVMe health
log, and mount options from the volume capability flags. `inodes()` remains
Linux/Android-only and returns `None` on Windows. Other platforms return empty
vectors or `None`.

`DiskHealth` combines sysfs data with native SMART reads when possible. Fields
are `healthy`, `temperature_celsius`, `wear_level_percent`, `power_on_hours`,
`reallocated_sectors`, `pending_sectors`, `media_errors`, `model`, `serial` and
`firmware`. `DiskIo` contains `read_bytes`, `write_bytes`, `read_operations`,
`write_operations`, `io_time_ms` and `weighted_io_time_ms`. `InodeUsage`
contains `total`, `free` and `used`.

SMART caveat: sysfs health data is read first and may work without special
privileges. Native SMART reads (NVMe Get Log Page or ATA SMART READ DATA) open
`/dev/<device>` and issue ioctls; this normally requires root, or read access to
the block device plus `CAP_SYS_RAWIO`. Without that access, SMART-only fields
remain `None`, while sysfs-derived fields can still be returned.

## Network

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::network::Networks;

let mut networks = Networks::new_with_refreshed_list()?;

for (name, data) in &networks {
    println!("{} state={} mtu={} mac={}",
        name.to_string_lossy(), data.operational_state(), data.mtu(), data.mac_address());
    println!("  received={} total={} transmitted={} total={}",
        data.received(), data.total_received(),
        data.transmitted(), data.total_transmitted());
    for ip in data.ip_networks() {
        println!("  ip {ip}");
    }
    if let Some(wireless) = data.wireless() {
        println!("  ssid={:?} signal={:?} dBm quality={:?} freq={:?} MHz",
            wireless.ssid, wireless.signal_dbm,
            wireless.link_quality, wireless.frequency_mhz);
    }
}

for route in networks.routes() {
    println!("route {} -> {} via {} metric={:?} prefix={:?}",
        route.interface, route.destination, route.gateway,
        route.metric, route.prefix_length);
}
for dns in networks.dns_servers() {
    println!("dns {dns}");
}
for connection in networks.connections() {
    println!("{} {} -> {} state={} inode={} uid={:?}",
        connection.protocol, connection.local_address, connection.remote_address,
        connection.state, connection.inode, connection.uid);
}

std::thread::sleep(std::time::Duration::from_secs(1));
networks.refresh(true);
# Ok(())
# }
```

`Networks` is a map from interface name (`OsString`) to `NetworkData` and
implements `Deref<Target = HashMap<OsString, NetworkData>>` plus `IntoIterator`
for `&Networks`. `NetworkData` exposes byte/packet/error counters, `mac_address`,
`ip_networks`, `mtu`, `transmit_link_speed`, `receive_link_speed` and
`operational_state`. Delta counters (`received`, `transmitted`, ...) need two
refreshes; total counters (`total_received`, ...) are accumulated. `Networks::new_with_refreshed_addresses()` returns interface names,
MAC addresses and IP networks without link counters or wireless details; on
Linux and Android it uses a single `getifaddrs` pass, while other platforms
fall back to `new_with_refreshed_list()`.

`MacAddr` wraps `[u8; 6]`, exposes `UNSPECIFIED` and `is_unspecified()`, parses
from strings and implements `Display`. `IpNetwork` exposes `addr` and `prefix`,
parses from `address/prefix` and implements `Display`.
`InterfaceOperationalState` mirrors RFC 2863 and implements `Display`.

On Linux, Android and Windows, `routes()` returns IPv4/IPv6 `Route` entries with
`destination`, `gateway`, `interface`, `metric`, `prefix_length` and `flags`;
`dns_servers()` reads configured DNS servers, `connections()` returns open TCP
and UDP (IPv4 and IPv6) sockets, and `neighbors()` returns ARP/NDP `Neighbor`
entries (`ip`, `mac_address`, `interface`, `state`, `is_router`). Linux/Android
use netlink `RTM_GETNEIGH` with a `/proc/net/arp` fallback; Windows uses
`GetIpNetTable2` for IPv4 and IPv6; macOS reads `NET_RT_FLAGS`/`RTF_LLINFO`
route messages (resolved entries map to `Reachable`, entries without a MAC to
`Incomplete`, and routers are flagged with `RTF_ROUTER`). On Linux/Android
`connections()` also lists Unix sockets.
`Connection` fields are `protocol`, `local_address`, `remote_address`, `state`,
`inode` and `uid`. Unix connections use protocol `unix`, a socket path or
`(unnamed)` as local address, an empty remote address, Unix connection states,
and `uid: None`. Windows does not expose socket inodes or numeric user IDs, so
`inode` is `0` and `uid` is `None`. `NetworkData` also exposes link details:
`duplex()`, `carrier()`, `carrier_changes()`, dropped/multicast/collision
counters and FIFO error counters. Linux/Android read them from
`/sys/class/net`; Windows fills `carrier()` and the dropped counters from
`MIB_IF_ROW2` and leaves the remaining fields `None`/`0`; macOS fills `carrier()`
from `IFF_RUNNING`, `rx_dropped()` from `ifi_iqdrops`, `tx_dropped()` from
`ifmd_snd_drops`, plus multicast and collision counters, while `duplex()` and
`carrier_changes()` stay `None` and FIFO errors are `0`.
`NetworkData::wireless()` returns `WirelessInfo` with `ssid`, `signal_dbm`,
`link_quality` and `frequency_mhz` through nl80211/wireless extensions on
Linux/Android and the WLAN API on Windows. Other platforms return empty
collections or `None`.

## Users and groups

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::user::{Groups, Users};

let users = Users::new_with_refreshed_list()?;
for user in &users {
    println!("{} id={:?} primary_group={:?}", user.name(), user.id(), user.group_id());
    for group in user.groups() {
        println!("  group {} ({:?})", group.name(), group.id());
    }
}
if let Some(user) = users.get_user_by_id(users[0].id()) {
    println!("lookup: {}", user.name());
}

let groups = Groups::new_with_refreshed_list()?;
for group in &groups {
    println!("{} ({:?})", group.name(), group.id());
}
# Ok(())
# }
```

`User` exposes `id()`, `group_id()`, `name()` and `groups()`. `Group` exposes
`id()` and `name()`. `Users` and `Groups` expose `new()`,
`new_with_refreshed_list()`, `refresh()` and slice-like access;
`Users::get_user_by_id()` resolves a UID when the user database is loaded.
`Uid` and `Gid` live in `sinf::common`, implement `Deref`, `Display`, `FromStr`
and `TryFrom<usize>` where the platform supports it. On Windows both wrap a
security identifier (SID); `Group::id()` is the group SID and `User::group_id()`
returns `Some(SID)` when the primary group can be resolved.

## Components

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::component::Components;

let mut components = Components::new_with_refreshed_list()?;
for component in &components {
    println!("{} id={:?} temp={:?} max={:?} critical={:?}",
        component.label(), component.id(), component.temperature(),
        component.max(), component.critical());
}
components.refresh(true);
# Ok(())
# }
```

`Component` exposes `temperature()`, `max()`, `critical()`, `label()`, `id()`
and `refresh()`. Values are `None` when the platform or driver does not expose
the sensor. `Components` supports `new()`, `new_with_refreshed_list()`,
`refresh(remove_not_listed_components)` and slice-like access.

## GPUs

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::gpu::Gpus;

let gpus = Gpus::new_with_refreshed_list()?;
for gpu in &gpus {
    println!("pci={} vendor={:?} model={:?} usage={:?}% memory={:?}/{:?}",
        gpu.pci(), gpu.vendor(), gpu.model(), gpu.usage(),
        gpu.used_memory(), gpu.total_memory());
}
# Ok(())
# }
```

`Gpu` exposes `pci()`, `vendor()`, `model()`, `usage()`, `total_memory()` and
`used_memory()`; GPUs compare and order by PCI address. `PCI` exposes `domain`,
`bus`, `device` and `function`, implements `Display` and `FromStr`, and accepts
the synthetic M-series address. `Gpus` supports `new()`,
`new_with_refreshed_list()`, `new_with_refreshed_names()`,
`refresh(remove_not_listed_gpus)` and slice-like access.
`new_with_refreshed_names()` fills only vendor/model names (usage and memory
stay `None`); on Linux and Android it resolves display-class PCI devices and
`pci.ids` names without NVML/Vulkan initialization, and other platforms fall
back to `new_with_refreshed_list()`.

GPU support depends on the platform and drivers. Apple M-series GPUs use a
synthetic PCI address. Vendor names come from the embedded
[PCI vendor ID table](reference/pci-vendor-ids.md).

## Hardware inventory

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::hardware::Hardware;

let mut hardware = Hardware::new()?;

if let Some(bios) = &hardware.bios {
    println!("BIOS: {:?} {:?} {:?}", bios.vendor, bios.version, bios.release_date);
}
if let Some(board) = &hardware.board {
    println!("board: {:?} {:?} {:?}", board.vendor, board.name, board.version);
}
if let Some(chassis) = &hardware.chassis {
    println!("chassis: {:?} {:?} {:?}", chassis.vendor, chassis.kind, chassis.serial);
}
for dimm in &hardware.memory_devices {
    println!("RAM {:?}: {:?} bytes {:?} {:?}",
        dimm.locator, dimm.size_bytes, dimm.memory_type, dimm.part_number);
}
for pci in &hardware.pci_devices {
    println!("PCI {} {:04x}:{:04x} class={:#x} driver={:?}",
        pci.address, pci.vendor_id, pci.device_id, pci.class, pci.driver);
}
for usb in &hardware.usb_devices {
    println!("USB {:04x}:{:04x} bus={} device={} product={:?} driver={:?}",
        usb.vendor_id, usb.product_id, usb.bus, usb.device, usb.product, usb.driver);
}
for battery in &hardware.batteries {
    println!("battery {} status={:?} capacity={:?}% health={:?}",
        battery.name, battery.status, battery.capacity, battery.health);
}
for supply in &hardware.power_supplies {
    println!("power {:?} {} online={:?} present={:?} capacity={:?}",
        supply.kind, supply.name, supply.online, supply.present, supply.capacity);
}
for sensor in &hardware.sensors {
    println!("sensor {:?} {} {} = {} min={:?} max={:?} critical={:?} alarm={:?}",
        sensor.kind, sensor.device, sensor.label, sensor.value,
        sensor.min, sensor.max, sensor.critical, sensor.alarm);
}
for display in &hardware.displays {
    println!("display {} {:?} {:?} {}x{} mm", display.name, display.manufacturer,
        display.model, display.width_mm.unwrap_or(0), display.height_mm.unwrap_or(0));
}
for storage in &hardware.storage_devices {
    println!("storage {} {:?} {} bytes removable={} rotational={}",
        storage.name, storage.model, storage.size_bytes,
        storage.removable, storage.rotational);
}
for network in &hardware.network_devices {
    println!("net {} bus={:?} wireless={} usb={:?} pci={:?}",
        network.name, network.bus_type, network.is_wireless,
        network.usb, network.pci_address);
}

hardware.refresh();
# Ok(())
# }
```

`Hardware` fields are `bios`, `board`, `chassis`, `memory_devices`,
`network_devices`, `pci_devices`, `usb_devices`, `batteries`, `power_supplies`,
`sensors`, `displays` and `storage_devices`. `Hardware::refresh()` reloads the
snapshot and keeps the previous one if the reload fails.
`Hardware::new_with_specifics(HardwareRefreshKind)` loads only the selected
sections. Build the kind from `HardwareRefreshKind::nothing()` or `everything()`
with `with_firmware()`, `with_memory_devices()`, `with_network_devices()`,
`with_pci_devices()`, `with_usb_devices()`, `with_power_supplies()`,
`with_sensors()`, `with_displays()` and `with_storage_devices()` (each has a
`without_*` counterpart and a getter). Linux, Android and macOS run only those
loaders; Windows and stub backends delegate to the full `Hardware::new()`.

- `Bios` fields: `vendor`, `version`, `release_date`.
- `Board` fields: `vendor`, `name`, `version`, `serial`, `asset_tag`.
- `Chassis` fields: `vendor`, `kind`, `serial`, `asset_tag`.
- `MemoryDevice` fields: `locator`, `bank`, `is_populated`, `size_bytes`,
  `speed_mts`, `configured_speed_mts`, `memory_type`, `form_factor`,
  `manufacturer`, `serial`, `part_number`.
- `PciDevice` fields: `address`, `vendor_id`, `device_id`, `class`,
  `subsystem_vendor_id`, `subsystem_device_id`, `revision`, `driver`,
  `current_link_speed_gtps`, `current_link_width`, `max_link_speed_gtps`,
  `max_link_width`, `numa_node`, `iommu_group`.
- `UsbDevice` fields: `bus`, `device`, `vendor_id`, `product_id`,
  `manufacturer`, `product`, `serial`, `class`, `speed`, `version`, `driver`.
- `Battery` fields: `name`, `status`, `capacity`, `energy_now`, `energy_full`,
  `power_draw`, `voltage`, `cycle_count`, `health`, `manufacturer`, `model`,
  `serial`, `technology`.
- `PowerSupply` fields: `name`, `kind`, `status`, `online`, `present`,
  `capacity`, `capacity_level`, energy/charge/power/current/voltage counters,
  remaining times, `cycle_count`, `health`, `manufacturer`, `model`, `serial`,
  `technology`, `scope` and `temperature_celsius`; `PowerSupplyKind` is
  `Battery`, `Ups`, `Mains`, `Usb`, `Wireless`, `Unknown` or `Other(String)`.
- `Sensor` fields: `id`, `device`, `label`, `kind`, `value`, `min`, `max`,
  `critical`, `alarm`; `SensorKind` is `Temperature`, `Fan`, `Voltage`,
  `Current`, `Power`, `Humidity`, `Pwm`, `Energy` or `Other`.
- `Display` fields: `name`, `manufacturer`, `product_code`, `serial`, `week`,
  `year`, `width_mm`, `height_mm`, `model`.
- `StorageDevice` fields: `name`, `path`, `model`, `serial`, `firmware`,
  `vendor`, `size_bytes`, `removable`, `rotational`.
- `NetworkDevice` fields: `name`, `driver`, `pci_address`, `virtual_device`,
  `bus_type`, `usb`, `is_wireless`.

`NetworkBusType` is `Pci`, `Usb`, `Platform`, `Virtual` or `Other`.
`NetworkDevice.usb` is correlated `UsbNetworkInfo` (`bus`, `device`,
`vendor_id`, `product_id`, `manufacturer`, `product`, `serial`) when the
interface is attached over USB; non-network USB devices are not added to the
list. Wireless interfaces are marked with `is_wireless`.

Hardware inventory is implemented by the Linux backend on Linux and Android,
by the Windows backend, and partially on macOS. On Android many firmware, DMI,
EDID and hwmon sources are absent, so the inventory is best-effort and often
sparse. Windows uses SMBIOS, SetupAPI and Win32 and leaves sections empty when
the hypervisor omits them. macOS fills `power_supplies` and `batteries` through
IOKit.ps and `sensors` with temperature sensors from the existing SMC/HID
component backend when the `component` feature is enabled; firmware, PCI, USB,
display and storage sections stay empty. iOS, FreeBSD and NetBSD return
`Error::Unsupported`. Missing permissions or drivers produce empty fields or
lists, not a hard failure for the whole snapshot.

## serde

```rust,ignore
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use sinf::system::System;

let mut sys = System::new_all()?;
sys.refresh_all();

let json = serde_json::to_string_pretty(&sys)?;
println!("{json}");
# Ok(())
# }
```

With the `serde` feature, live snapshots implement `Serialize`: `System`,
`Process`, `Cpu`, `Disk`, `Component`, `Gpu`, `NetworkData`, `User`, `Group`,
`Motherboard`, `Product` and the collection wrappers. `Hardware` and value types
implement both `Serialize` and `Deserialize`, including `MemoryDetails`,
`CpuDetails`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage`, `Route`,
`Connection`, `WirelessInfo`, `LinkDuplex`, `Neighbor`, `NeighborState`,
`ProcessIo`, `ProcessNamespace`, `ProcessNetwork`, `ProcessLimit`,
`ProcessLimits`, `ProcessCapabilities`, `CGroupDetails`, `CGroupMemory`,
`CGroupCpu`, `CGroupPids`, `CGroupIo`, `VirtualizationInfo`, `MacAddr`,
`IpNetwork`, `PCI`, `DiskKind`, `Signal`, `ProcessStatus`, `ThreadKind`,
`KillError`, `DiskUsage`, `LoadAvg`, `CGroupLimits`, `PowerSupply`,
`PowerSupplyKind`, `Sensor`, `SensorKind` and the other hardware inventory types.

`Networks` serializes as an object keyed by interface name. `Pid` is always a
JSON number; `Uid` and `Gid` are JSON strings. Unavailable values are `null`.
`Process` serialization includes `environ`, `exe`, `cwd` and `root`, which may
contain sensitive host data; redact them before logging or sharing snapshots.
See [serde support](serde.md) for the stable field names and privacy notes.

## Threading

Snapshot types are `Send` and `Sync` on supported targets, but platform-opaque
state can impose extra bounds. The `multithread` feature enables parallel
refreshes and parallel collection of extended details when the backend exposes
independent work and the workload is large enough. All backends use `rayon`,
including Windows. Small collectors stay sequential to avoid thread overhead. The feature
does not change the public API. CPU and process usage still require at least
`MINIMUM_CPU_UPDATE_INTERVAL` between reads.

## Platform limitations

| Platform | Core domains | Extended system/disk/network/process details | Hardware inventory |
|---|---|---|---|
| Linux | Yes | Yes | Yes |
| Android | Yes | Yes | Best effort |
| Raspberry Pi (Linux) | Yes | Yes | Yes |
| macOS | Yes | Partial native backend (power sources, sensors, network link details, neighbours, tasks/thread count, CPU identity, virtualization); unsupported fields are empty or `None` | Partial (IOKit.ps power supplies/batteries, SMC/HID temperature sensors) |
| iOS | Yes | No; basic values, empty collections or `None` | `Error::Unsupported` |
| Windows | Yes | Partial native backend; unsupported fields are empty or `None` | Partial (SMBIOS/SetupAPI/Win32) |
| FreeBSD / NetBSD | Yes | No; basic values, empty collections or `None` | `Error::Unsupported` |

Additional notes:

- Extended memory details (huge pages, PSI, NUMA, zram, EDAC), CPU details
  (flags, topology, caches, governors, frequencies, temperature, power, identity
  and microcode), disk extras (partitions, health/SMART, inodes, mount options,
  I/O), power supplies/UPS, hwmon sensor thresholds/humidity/energy/read-only
  PWM, network extras (link details, ARP/NDP neighbours, routes, DNS,
  connections, wireless), detailed cgroup v2 (v1 best effort), process extras
  (limits, capabilities, seccomp, no_new_privs, OOM scores, supplementary
  groups, thread count, open file list, priority/nice/affinity, I/O, namespaces,
  security context, socket inodes, cgroup path and TCP network usage),
  SMBIOS/PCIe inventory extras and virtualization/container detection are Linux
  and Android implementations. Windows provides a native subset: memory cache,
  CPU flags/topology/caches/frequency/identity/microcode, partitions, SMART
  health, mount options, disk I/O, routes, DNS, TCP/UDP connections, WLAN,
  ARP/NDP neighbours, link carrier/drop counters, SMBIOS empty slots, PCIe
  link/NUMA, process priority/nice/affinity/I/O/integrity/supplementary
  groups/thread count, power supplies and virtualization detection. macOS
  provides a native subset: power supplies/batteries, temperature sensors, link
  carrier/drop/multicast/collision counters, ARP/NDP neighbours, 64-bit tasks
  and thread count, CPU identity and hypervisor detection. Unsupported fields return basic values,
  empty collections or `None`. iOS, FreeBSD and NetBSD use the basic fallback.
- Process `network_usage()` is TCP-only. UDP and Unix socket traffic is not
  included, even though `Networks::connections()` lists those sockets. On
  Windows, enabling byte collection through `SetPerTcpConnectionEStats` usually
  requires administrator privileges; `tcp_sockets` is still populated.
- `Disk::health()` may return sysfs-derived data without root, but native SMART
  fields normally require root or equivalent raw-device access.
- Network mounts are excluded from the disk list by default. Enabling
  `DiskRefreshKind::with_network()` can hang on Linux with hard CIFS/NFS
  mounts.
- Containers and WSL may not expose the host's `hwmon`, `thermal`, DMI or EDID
  devices; results can be empty or differ from the host.
- `apple-sandbox` avoids Apple-restricted APIs for App Store builds; on macOS it
  stubs process enumeration, signals and component sensors, while memory, CPU,
  network and IOKit.ps power-source data remain available.
- Unsupported targets are rejected at compile time with a clear
  `compile_error!`.

## Windows-specific behavior

Windows has a native backend in `src/platform/windows`. All `unsafe` code and
Win32/WMI/SetupAPI calls live under `src/platform/windows/ffi/`; the rest of the
backend only contains parsing and safe mapping.

### Hardware inventory

`Hardware::new()` returns `Ok` on Windows and fills the sections that the OS
exposes:

- `bios`: SMBIOS type 0 (vendor, version, release date).
- `board`: SMBIOS type 2. Some hypervisors do not emit type 2, so `board` can
  be `None` even when the rest of the inventory is available.
- `chassis`: SMBIOS type 3 (vendor, chassis kind, serial, asset tag).
- `memory_devices`: installed modules and empty slots from SMBIOS type 17
  (locator, bank, `is_populated`, size, speed, configured speed, type, form
  factor, manufacturer, serial and part number).
- `pci_devices`: present PnP devices with a `PCI\` hardware ID. The address is
  formatted as `0000:bus:device.function`, and vendor/device/subsystem/revision
  are parsed from the hardware ID. `class` is mapped from the Windows device
  class name when a known mapping exists. Current/max PCIe link speed and width
  and the NUMA node are read from SetupAPI device properties when Windows
  exposes them; `iommu_group` stays `None` on Windows.
- `usb_devices`: present PnP devices with a `USB\` hardware ID. VID/PID,
  manufacturer, product description, serial (when exposed in the hardware ID)
  and the raw driver key are reported. USB class/speed are not exposed by the
  generic PnP properties and remain `0`/`None`.
- `displays`: `EnumDisplayDevicesW` plus its monitor enumeration. The model and
  PNP manufacturer/product code are read from the monitor ID when available;
  EDID-only fields such as week, year and physical size remain `None`.
- `batteries` and `power_supplies`: AC mains status from
  `GetSystemPowerStatus`, plus system battery details from the Windows battery
  class device interface (`IOCTL_BATTERY_QUERY_TAG`/`IOCTL_BATTERY_QUERY_INFORMATION`/
  `IOCTL_BATTERY_QUERY_STATUS`) with a `CallNtPowerInformation` fallback:
  capacities, voltage, power/current, cycles, chemistry, manufacturer, serial
  and temperature when the battery exposes them. UPS, USB and wireless supplies
  are not enumerated on Windows.
- `storage_devices`: physical drives (`\\.\PhysicalDriveN`) with model,
  serial, firmware, size, removable and rotational flags.
- `network_devices`: physical interfaces after the same duplicate/virtual
  filter used by `Networks`, with the WLAN flag from the WLAN API.
- `sensors`: the ACPI thermal zone read through WMI, when the firmware exposes
  one, including critical and passive trip points (`max`/`critical`) when WMI
  reports them. VMs commonly have no ACPI thermal zone.

SMBIOS and SetupAPI access normally do not require elevation. Some fields are
simply absent in VMs, containers or minimal images; the inventory is still
returned with empty optional sections.

### System, memory and CPU

`memory_details()` fills `total`, `free`, `available`, `used`, swap and
`cached`. On Windows `free` is the available physical memory (the standard API
does not expose a separate free value). `buffers`, `shared`, `slab_reclaimable`,
PSI, NUMA, zram, EDAC and huge-page counters stay zero, `None` or empty.

`cpu_details()` fills:

- `flags` from CPUID (x86/x86_64);
- `vendor_id`, `model_name`, `family`, `model` and `stepping` from CPUID with a
  registry (`ProcessorNameString`/`Identifier`) fallback;
- `microcode` from the `Update Revision` registry value, formatted like Linux
  `/proc/cpuinfo` (`0x...`);
- `sockets`, `cores` and `caches` from `GetLogicalProcessorInformationEx`;
- `per_cpu` with current/max frequency from `CallNtPowerInformation`;
- `governor` as the active Windows power-scheme name;
- `min_frequency_mhz` derived from the power scheme's processor throttle
  minimum percentage;
- `temperature_celsius` from the ACPI thermal zone when WMI exposes it.

Per-CPU temperature and package power remain `None`: Windows has no standard
per-core temperature API, and package power requires vendor drivers/RAPL or
performance counters that are not universally present.

`System::virtualization()` detects hypervisors from SMBIOS/registry firmware
strings and the CPUID hypervisor signature (for example `QEMU/KVM`, `VMware`,
`VirtualBox`, `Microsoft Hyper-V` or `Xen`). Container detection is
best-effort and checks well-known environment markers (`KUBERNETES_SERVICE_HOST`,
`DOCKER_CONTAINER`, `CONTAINER_SANDBOX_MOUNT_POINT` and the default Windows
container user names); everything runs without external commands or daemons.

### Disks

`Disk::partitions()` uses the physical-drive layout
(`IOCTL_DISK_GET_DRIVE_LAYOUT_EX`) and maps each partition to its mounted
volume (`IOCTL_STORAGE_GET_DEVICE_NUMBER`). Optical drives report no
partitions. `Disk::health()` uses the storage management status, ATA SMART
predict-failure data and the NVMe health log when the device supports them.
`Disk::mount_options()` reports volume capability flags and `Disk::io()` reports
the `DISK_PERFORMANCE` counters. `Disk::inodes()` returns `None`: Windows has
no inode table or `statvfs`-style inode counts.

### Network

`Networks::routes()` uses `GetIpForwardTable2`; `dns_servers()` uses
`GetAdaptersAddresses`; `connections()` uses `GetExtendedTcpTable` and
`GetExtendedUdpTable` for IPv4/IPv6; `neighbors()` uses `GetIpNetTable2` for
IPv4 and IPv6. Windows does not expose socket inodes or numeric UIDs, so
`Connection::inode` is `0` and `Connection::uid` is `None`.
`NetworkData::wireless()` uses the WLAN API (SSID, quality, approximate dBm and
channel frequency). `NetworkData::carrier()` maps `MediaConnectState`, and
`rx_dropped()`/`tx_dropped()` use `InDiscards`/`OutDiscards` from
`MIB_IF_ROW2`. Duplex, carrier-change count, multicast-only packet counts,
collisions and FIFO errors are not exposed by the Windows IP Helper API and
stay `None`/`0`.

### Processes

Windows implements `tasks()`, `open_files_list()`, `priority()`, an approximate
`nice()`, `affinity()`, `io()` and `security_context()`:

- `open_files_list()` enumerates handles with
  `NtQuerySystemInformation(SystemExtendedHandleInformation)`, identifies the
  `File` object type dynamically, duplicates the handles and resolves paths
  with `GetFinalPathNameByHandleW`.
- `priority()` is the raw `GetPriorityClass` value; `nice()` is an
  approximation based on that class.
- `affinity()` covers the current processor group.
- `io()` fills the byte counters from `GetProcessIoCounters`; syscall counters
  are zero.
- `security_context()` returns the token integrity level (`Low`, `Medium`,
  `High`, `System`, ...).
- `network_usage()` uses TCP extended statistics. `tcp_sockets` is populated
  for the process's TCP sockets. Enabling byte collection through
  `SetPerTcpConnectionEStats` normally requires administrator privileges; when
  that fails, the byte counters remain `0`. UDP traffic is not included.
- `supplementary_groups()` returns the SIDs of the non-deny-only groups in the
  process token.
- `thread_count()` returns the thread count from the Toolhelp process snapshot.
- `namespaces()`, `socket_inodes()`, `limits()`, `capabilities()`,
  `seccomp_mode()`, `no_new_privs()`, `oom_score()`, `oom_score_adj()`,
  `cgroup_path()` and `cgroup()` return `None`; those interfaces are Linux/Android
  specific. `System::cgroup_details()` also returns `None`.

### Multithreading

`multithread` uses `rayon` on Windows, the same as the Unix backends. Windows
parallelizes first-refresh process creation, disk volume/partition collection,
network route/socket-table collection and independent hardware inventory
sections. Small workloads stay sequential. GPU counters are attached
sequentially to avoid sharing a single PDH query between workers.

### VM caveats

In a VM, SMBIOS may omit `board` or expose generic names, ACPI may not expose a
thermal zone, there may be no battery, and per-core temperature/package power
are unavailable. PCI/USB, storage, memory modules, partitions, routes, sockets
and process data still work as long as the guest exposes the corresponding
devices/APIs.

## macOS-specific behavior

The macOS backend lives in `src/platform/apple`; unsafe bindings stay under
`src/platform/apple/ffi/` and `src/platform/apple/macos/ffi/`.

### Hardware inventory

`Hardware::new()` returns `Ok` on macOS and fills the sections available from
IOKit and the component backend:

- `power_supplies` and `batteries`: IOKit.ps power sources, classified as
  battery, UPS, USB or mains. The dictionary fields exposed by Apple are mapped
  to `present`, charging `status`, `capacity` (percentage), `voltage` (µV),
  `current` (µA), derived `power_draw` (µW) when both are present,
  `time_to_empty_seconds`/`time_to_full_seconds` (minutes converted to
  seconds), `health`, `serial` and `temperature_celsius`. An `AC Power` mains
  entry is added while macOS reports AC as the providing source. Fields that
  IOKit.ps does not expose (energy/charge counters, cycles, manufacturer,
  model, technology) stay `None`.
- `sensors`: temperature sensors from the existing SMC/HID component backend
  when the `component` feature is enabled. `max` and `critical` are filled when
  available; `min`, `alarm` and non-temperature sensor kinds are absent.
- `bios`, `board`, `chassis`, `memory_devices`, `network_devices`,
  `pci_devices`, `usb_devices`, `displays` and `storage_devices` remain empty or
  `None`.

### Network

`NetworkData::carrier()` uses `IFF_RUNNING`; `rx_dropped()` maps
`if_data64.ifi_iqdrops`, `tx_dropped()` maps `ifmd_snd_drops`, and
`rx_multicast()`/`tx_multicast()`/`collisions()` map `ifi_imcasts`,
`ifi_omcasts` and `ifi_collisions`. `duplex()` and `carrier_changes()` stay
`None`, and FIFO error counters are `0`. `Networks::neighbors()` reads the
routing table with `NET_RT_FLAGS`/`RTF_LLINFO` and returns IPv4 and IPv6
neighbours with MAC address, interface name, `Reachable`/`Incomplete` state and
the `RTF_ROUTER` flag. Routes, DNS servers, socket connections and wireless
information stay empty/`None` on macOS.

### Processes

When not sandboxed, `Process::tasks()` returns the 64-bit thread IDs from
`PROC_PIDLISTTHREADS`. On macOS `Pid` is backed by `u64` so those identifiers
fit in `HashSet<Pid>`; process IDs remain small values. `Process::thread_count()`
returns `proc_taskinfo.pti_threadnum`. The Linux-specific process extensions
(`limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, OOM scores,
`supplementary_groups`, `cgroup_path`, `cgroup`) and `System::cgroup_details()`
return `None`.

### System, CPU and virtualization

`System::cpu_details()` returns the per-CPU list from the basic CPU data plus
`vendor_id` and `model_name` from sysctl; family/model/stepping/microcode are
read from `machdep.cpu.*` when the kernel exposes them (Intel Macs). Flags,
topology, caches and per-CPU temperatures remain empty/`None`.
`System::virtualization()` checks `sysctl kern.hv_vmm_present` and reports
`Virtual machine` when running under a hypervisor; container detection is not
applicable and stays `None`.

## Method index

| Type | Methods |
|---|---|
| `System` | `new`, `new_all`, `new_with_specifics`, `refresh_specifics`, `refresh_all`, `refresh_memory`, `refresh_memory_specifics`, `refresh_cpu_usage`, `refresh_cpu_frequency`, `refresh_cpu_list`, `refresh_cpu_all`, `refresh_cpu_specifics`, `refresh_processes`, `refresh_processes_specifics`, `processes`, `process`, `processes_by_name`, `processes_by_exact_name`, `open_files_lists`, `process_network_usages`, `global_cpu_usage`, `cpus`, `total_memory`, `free_memory`, `available_memory`, `used_memory`, `total_swap`, `free_swap`, `used_swap`, `cgroup_limits`, `cgroup_details`, `memory_details`, `cpu_details`, `virtualization`, `uptime`, `boot_time`, `load_average`, `name`, `kernel_version`, `os_version`, `long_os_version`, `distribution_id`, `distribution_id_like`, `kernel_long_version`, `host_name`, `cpu_arch`, `physical_core_count`, `open_files_limit` |
| `Process` | `kill`, `kill_with`, `kill_and_wait`, `kill_with_and_wait`, `wait`, `name`, `cmd`, `exe`, `pid`, `cgroup_limits`, `environ`, `cwd`, `root`, `memory`, `virtual_memory`, `parent`, `status`, `start_time`, `run_time`, `cpu_usage`, `accumulated_cpu_time`, `disk_usage`, `user_id`, `effective_user_id`, `group_id`, `effective_group_id`, `session_id`, `tasks`, `thread_kind`, `exists`, `open_files`, `open_files_limit`, `gpu_usage`, `gpu_memory`, `open_files_list`, `priority`, `nice`, `affinity`, `io`, `namespaces`, `security_context`, `socket_inodes`, `network_usage`, `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, `oom_score`, `oom_score_adj`, `supplementary_groups`, `thread_count`, `cgroup_path`, `cgroup` |
| `Cpu` | `name`, `brand`, `vendor_id`, `frequency`, `usage` |
| `NetworkData` | `received`, `total_received`, `transmitted`, `total_transmitted`, `packets_received`, `total_packets_received`, `packets_transmitted`, `total_packets_transmitted`, `errors_on_received`, `total_errors_on_received`, `errors_on_transmitted`, `total_errors_on_transmitted`, `mac_address`, `ip_networks`, `mtu`, `transmit_link_speed`, `receive_link_speed`, `operational_state`, `duplex`, `carrier`, `carrier_changes`, `rx_dropped`, `tx_dropped`, `rx_multicast`, `tx_multicast`, `collisions`, `rx_fifo_errors`, `tx_fifo_errors`, `wireless` |
| `Disk` | `kind`, `id`, `name`, `file_system`, `mount_point`, `total_space`, `available_space`, `is_removable`, `is_read_only`, `usage`, `refresh`, `refresh_specifics`, `partitions`, `health`, `inodes`, `mount_options`, `io` |
| `Disks` | `new`, `new_with_refreshed_list`, `new_with_refreshed_list_specifics`, `refresh`, `refresh_specifics`, `partitions` |
| `Networks` | `new`, `new_with_refreshed_list`, `new_with_refreshed_addresses`, `refresh`, `routes`, `dns_servers`, `neighbors`, `connections` |
| `Component` / `Components` | `temperature`, `max`, `critical`, `label`, `id`, `refresh`; `Components::{new, new_with_refreshed_list, refresh, refresh_temperatures}` |
| `Gpu` / `Gpus` | `pci`, `vendor`, `model`, `usage`, `total_memory`, `used_memory`; `Gpus::{new, new_with_refreshed_list, new_with_refreshed_names, new_with_refreshed_list_without_vulkan, refresh}` |
| `User` / `Users` | `id`, `group_id`, `name`, `groups`; `Users::{new, new_with_refreshed_list, refresh, get_user_by_id}` |
| `Group` / `Groups` | `id`, `name`; `Groups::{new, new_with_refreshed_list, refresh}` |
| `Hardware` | `new`, `new_with_specifics`, `refresh` |

## Enum variants

| Enum | Variants |
|---|---|
| `UpdateKind` | `Never`, `Always`, `OnlyIfNotSet` |
| `DiskKind` | `HDD`, `SSD`, `External`, `Network`, `DiskImage`, `Unknown(isize)` |
| `ProcessStatus` | `Idle`, `Run`, `Sleep`, `Stop`, `Zombie`, `Tracing`, `Dead`, `Wakekill`, `Waking`, `Parked`, `LockBlocked`, `UninterruptibleDiskSleep`, `Suspended`, `Unknown(u32)` |
| `ThreadKind` | `Kernel`, `Userland` |
| `KillError` | `SignalDoesNotExist`, `FailedToSendSignal` |
| `Signal` | `Hangup`, `Interrupt`, `Quit`, `Illegal`, `Trap`, `Abort`, `IOT`, `Bus`, `FloatingPointException`, `Kill`, `User1`, `Segv`, `User2`, `Pipe`, `Alarm`, `Term`, `Child`, `Continue`, `Stop`, `TSTP`, `TTIN`, `TTOU`, `Urgent`, `XCPU`, `XFSZ`, `VirtualAlarm`, `Profiling`, `Winch`, `IO`, `Poll`, `Power`, `Sys` |
| `InterfaceOperationalState` | `Up`, `Down`, `Testing`, `Unknown`, `Dormant`, `NotPresent`, `LowerLayerDown`, `Other` |
| `LinkDuplex` | `Full`, `Half` |
| `NeighborState` | `Incomplete`, `Reachable`, `Stale`, `Delay`, `Probe`, `Failed`, `NoArp`, `Permanent`, `Other(u16)` |
| `SensorKind` | `Temperature`, `Fan`, `Voltage`, `Current`, `Power`, `Humidity`, `Pwm`, `Energy`, `Other` |
| `PowerSupplyKind` | `Battery`, `Ups`, `Mains`, `Usb`, `Wireless`, `Unknown`, `Other(String)` |
| `NetworkBusType` | `Pci`, `Usb`, `Platform`, `Virtual`, `Other` |

## Public API index

| Module | Public items |
|---|---|
| `sinf::system` | `System`, `Process`, `Cpu`, `CpuCache`, `CpuCore`, `CpuDetails`, `CpuSocket`, `CpuState`, `HugePages`, `MemoryDetails`, `MemoryModule`, `MemoryPressure`, `NumaNode`, `Pressure`, `ZramDevice`, `Motherboard`, `Pid`, `get_current_pid`, `ProcessIo`, `ProcessNamespace`, `ProcessNetwork`, `ProcessLimit`, `ProcessLimits`, `ProcessCapabilities`, `CGroupDetails`, `CGroupMemory`, `CGroupCpu`, `CGroupPids`, `CGroupIo`, `VirtualizationInfo`, `Product`, `CpuRefreshKind`, `MemoryRefreshKind`, `ProcessRefreshKind`, `ProcessesToUpdate`, `RefreshKind`, `UpdateKind`, `CGroupLimits`, `KillError`, `LoadAvg`, `ProcessStatus`, `Signal`, `ThreadKind`, `MINIMUM_CPU_UPDATE_INTERVAL`, `SUPPORTED_SIGNALS` |
| `sinf::disk` | `Disk`, `Disks`, `DiskKind`, `DiskRefreshKind`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage` |
| `sinf::component` | `Component`, `Components` |
| `sinf::gpu` | `Gpu`, `Gpus`, `PCI` |
| `sinf::network` | `Networks`, `NetworkData`, `MacAddr`, `MacAddrFromStrError`, `IpNetwork`, `IpNetworkFromStrError`, `InterfaceOperationalState`, `LinkDuplex`, `Route`, `Neighbor`, `NeighborState`, `Connection`, `WirelessInfo` |
| `sinf::user` | `User`, `Users`, `Group`, `Groups` |
| `sinf::hardware` | `Hardware`, `HardwareRefreshKind`, `Bios`, `Board`, `Chassis`, `MemoryDevice`, `NetworkDevice`, `NetworkBusType`, `UsbNetworkInfo`, `PciDevice`, `UsbDevice`, `Battery`, `PowerSupply`, `PowerSupplyKind`, `Sensor`, `SensorKind`, `Display`, `StorageDevice` |
| `sinf::common` | `DiskUsage`, `Uid`, `Gid`, and `Sid` on Windows |
| `sinf::prelude` | Convenience re-exports of common types |
| `sinf::Error` | `Unsupported`, `Io`, `Other` |

## See also

- [API reference](api.md)
- [Features and platforms](features.md)
- [Refresh model](refresh.md)
- [serde support](serde.md)
- [Signals](signals.md)
- [Process IDs](pid.md)
- [PCI vendor IDs](reference/pci-vendor-ids.md)
- Focused snippets: [system](../snippets/system.md), [process](../snippets/process.md),
  [CPU](../snippets/cpu.md), [disk](../snippets/disk.md),
  [network](../snippets/network.md), [users](../snippets/user.md),
  [components](../snippets/component.md), [GPUs](../snippets/gpu.md),
  [hardware](../snippets/hardware.md), [refresh kinds](../snippets/refresh.md)
