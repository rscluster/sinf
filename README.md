<h1 align="center">sinf</h1>

<p align="center">
  <strong>Typed system information for Rust.</strong><br>
  Processes, CPU, memory, disks, components, GPUs, networks, users and hardware inventory.
</p>

<p align="center">
  <a href="https://crates.io/crates/sinf"><img alt="crates.io" src="https://img.shields.io/crates/v/sinf.svg"></a>
  <a href="https://docs.rs/sinf"><img alt="docs.rs" src="https://img.shields.io/docsrs/sinf.svg"></a>
  <a href="LICENSE"><img alt="license" src="https://img.shields.io/crates/l/sinf.svg"></a>
  <img alt="MSRV" src="https://img.shields.io/badge/MSRV-1.95-blue.svg">
</p>

<p align="center">
  <a href="https://github.com/rscluster/sinf/actions/workflows/CI.yml"><img alt="CI" src="https://github.com/rscluster/sinf/actions/workflows/CI.yml/badge.svg"></a>
  <a href="https://github.com/rscluster/sinf/actions/workflows/bsd.yml"><img alt="BSD" src="https://github.com/rscluster/sinf/actions/workflows/bsd.yml/badge.svg"></a>
  <a href="https://github.com/rscluster/sinf/actions/workflows/apple.yml"><img alt="Apple" src="https://github.com/rscluster/sinf/actions/workflows/apple.yml/badge.svg"></a>
  <a href="https://github.com/rscluster/sinf/actions/workflows/security.yml"><img alt="Security" src="https://github.com/rscluster/sinf/actions/workflows/security.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#community">Community</a>
</p>

## Why sinf

- **Typed, refreshable snapshots** of the local system, with platform data parsed inside the library.
- **Modular by domain**: enable only the features you need.
- **Safe public API**: public modules use `#![forbid(unsafe_code)]`; OS access stays behind safe platform wrappers.
- **Direct reads**: uses `procfs`/`sysfs`, Win32, IOKit and BSD syscalls. On Linux the default build depends only on `libc`; platform crates are used only on their targets.
- **Hardware inventory**: BIOS/SMBIOS (including empty memory slots), RAM modules, PCI/PCIe link details, USB, power supplies (batteries, UPS, mains), hwmon/SMC/ACPI sensors, displays and storage on Linux, Android, Windows and partially on macOS.
- **Additive fast snapshots**: `Hardware::new_with_specifics(HardwareRefreshKind)`, `Networks::new_with_refreshed_addresses()` and `Gpus::new_with_refreshed_names()` load only the data you need; Linux/Android use optimized paths, macOS honors selective hardware loaders, and other platforms keep the full behavior.
- **Checked**: cross-platform CI, fuzzing, `cargo audit` and `cargo deny`.

## Supported platforms

| Platform | Status |
|---|---|
| Linux, Android, Raspberry Pi | Full backend |
| Windows | Full backend |
| macOS, iOS | Shared Apple backend |
| FreeBSD, NetBSD | Full backend |
| Other targets | Rejected at compile time with a clear error |

Hardware inventory is implemented by the Linux backend on Linux and Android
(best effort on Android), and by the Windows backend using SMBIOS, SetupAPI and
Win32 APIs. On macOS the `hardware` module reports power supplies, batteries and
temperature sensors through IOKit.ps and the existing SMC/HID component backend;
the remaining sections are empty. iOS, FreeBSD and NetBSD return
`Error::Unsupported` for the `hardware` module. Minimum supported Rust version:
**1.95**.

### Extended coverage and limits

New detail methods are implemented per platform using direct OS interfaces. When
a platform, kernel interface or permission does not expose a value, the field is
`None`, `0` or an empty collection; the library does not synthesize values.

| Area | Linux / Android | Windows | macOS | iOS / FreeBSD / NetBSD |
|---|---|---|---|---|
| Power supplies (`Hardware::power_supplies`) | All `/sys/class/power_supply` entries: battery, UPS, mains, USB and wireless, with online/present, capacity, energy, charge, power, voltage, current, time remaining, cycles and temperature | AC mains status from `GetSystemPowerStatus`; system battery plus per-device battery-class details (energies, voltage, power/current, cycles, chemistry, temperature) through `IOCTL_BATTERY_QUERY_*` and `CallNtPowerInformation` fallback; UPS/USB/wireless supplies and charge counters are `None` | `power_supplies` and `batteries` from IOKit.ps: battery/UPS sources plus an AC mains entry when providing power, with present, charging status, capacity, health, serial and voltage/current/power/time/temperature when exposed; other hardware sections stay empty | `hardware` module returns `Error::Unsupported` |
| hwmon sensors (`Hardware::sensors`) | Temperature, fan, voltage, current, power, humidity, cumulative energy and read-only PWM (0-255), including `min`/`max`/`critical` thresholds and `alarm` | ACPI thermal zone temperature plus critical and passive trip points from WMI when available; humidity, energy, PWM, `min` and `alarm` are `None`/absent | Temperature sensors from the Apple SMC/HID component backend when the `component` feature is enabled (`min`/`alarm` and non-temperature kinds are `None`/absent) | `hardware` module returns `Error::Unsupported` |
| Network link details (`NetworkData`) | `duplex`, `carrier`, `carrier_changes`, dropped/multicast/collision and FIFO error counters from `/sys/class/net`; existing link speeds | Existing speed/state/traffic fields plus `carrier` and dropped counters (`InDiscards`/`OutDiscards`) from `MIB_IF_ROW2`; `duplex`, `carrier_changes`, multicast, collision and FIFO counters remain `None`/`0` | `carrier` from `IFF_RUNNING`; `rx_dropped` (`ifi_iqdrops`), `tx_dropped` (`ifmd_snd_drops`), multicast and collision counters from `if_data64`; `duplex` and `carrier_changes` are `None`, FIFO errors are `0` | Existing backend fields; the new counters are `None`/`0` |
| Neighbours (`Networks::neighbors`) | IPv4/IPv6 neighbour table through netlink `RTM_GETNEIGH`, with an IPv4 `/proc/net/arp` fallback | IPv4/IPv6 neighbour table through `GetIpNetTable2` with state, MAC, interface alias and router flag | IPv4/IPv6 ARP/NDP entries through `NET_RT_FLAGS`/`RTF_LLINFO`; resolved entries map to `Reachable`, entries without a MAC to `Incomplete`, and the router flag comes from `RTF_ROUTER` | Empty |
| Process details (`Process`) | `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, `oom_score`, `oom_score_adj`, `supplementary_groups`, `thread_count`, `cgroup_path` and `cgroup` from `/proc/<pid>` | `supplementary_groups` from process token group SIDs and `thread_count` from Toolhelp snapshots; `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, OOM scores, `cgroup_path` and `cgroup` are `None` | `thread_count` from `proc_taskinfo.pti_threadnum`; `tasks()` returns the 64-bit thread IDs reported by `PROC_PIDLISTTHREADS`; `limits`, `capabilities`, `seccomp_mode`, `no_new_privs`, OOM scores, `supplementary_groups`, `cgroup_path` and `cgroup` are `None` | `None` |
| Open files (`Process::open_files_list`, `System::open_files_lists`) | `/proc/<pid>/fd` links per process; the batch method loops over the given PIDs | System handle table enumerated per process; the batch method reads it once for all requested PIDs and omits processes it cannot open | `None` / empty map | `None` / empty map |
| GPU names-only (`Gpus::new_with_refreshed_names`) | PCI display devices and `pci.ids` names without NVML/Vulkan; usage and memory are `None` | DXGI adapters filtered by PCI address without creating the PDH GPU-engine query; usage and memory are `None` | Falls back to `new_with_refreshed_list()` | Falls back to `new_with_refreshed_list()` |
| Cached network details (`Networks::routes_cached`, `dns_servers_cached`) | Same as `routes()` / `dns_servers()` (live queries) | First result after each `refresh()` is cached | Same as `routes()` / `dns_servers()` (empty) | Same as `routes()` / `dns_servers()` (empty) |
| Cgroup details (`System::cgroup_details`, `Process::cgroup`) | Cgroup v2 complete (controllers, memory, CPU, pids, I/O, pressure); cgroup v1 best effort for memory, CPU and pids; v1 I/O accounting is not parsed | `None` | `None` | `None` |
| Inventory extras | SMBIOS memory slots with `is_populated`, PCIe current/max link speed and width, NUMA node, IOMMU group, CPU vendor/model/family/stepping/microcode | SMBIOS memory slots with `is_populated`; PCIe current/max link speed and width and NUMA node from SetupAPI device properties when exposed; CPU vendor/model/family/stepping/microcode; IOMMU group is `None` | CPU vendor/model from `Cpu`/sysctl and family/model/stepping/microcode via sysctl when exposed (Intel Macs); SMBIOS, PCIe, NUMA and IOMMU are absent | `hardware` module returns `Error::Unsupported` or basic values |
| Virtualization (`System::virtualization`) | Best-effort hypervisor detection from DMI strings and container detection from marker files and cgroup paths; no external commands, daemons or sockets | Best-effort hypervisor detection from firmware/registry strings and the CPUID hypervisor signature; container detection from well-known environment markers; no external commands, daemons or sockets | Hypervisor from `sysctl kern.hv_vmm_present` (`Virtual machine`); container detection is `None` | `None` fields |

Autonegotiation is deliberately not reported: Linux `/sys/class/net` does not
expose it and this library does not issue ethtool ioctls. PWM sensor values are
read-only; the library never writes to hwmon or power-supply controls.

Windows-specific notes (unreleased):

- CPU usage is sampled from
  `NtQuerySystemInformation(SystemProcessorPerformanceInformation)` per-processor
  deltas instead of PDH counters, so no PDH query is created; the first usage
  refresh records the baseline.
- `Gpus::new()` and `Gpus::new_with_refreshed_names()` do not create the PDH
  GPU-engine query. The names-only constructor lists DXGI adapters without
  memory or usage detail; the first full `refresh()` creates the query lazily.
- `Process::open_files_list()` walks the system-wide handle table per call;
  `System::open_files_lists(&pids)` reads it once for several processes.
- `Process::tasks()` scans the system thread list per PID and is slow;
  `Process::thread_count()` reads the Toolhelp process entry and is cheap.
- `Process::status()` reports `Run` for every process and `start_time()` is `0`
  when the process cannot be opened.
- `Networks::routes_cached()` and `Networks::dns_servers_cached()` cache the
  first result after each `refresh()` (`dns_servers()` costs a few
  milliseconds per call there).
- `Components::refresh()` re-probes the ACPI thermal zone through WMI (~ms)
  even with an empty list, and `System::cpu_details()` includes the power
  scheme, frequency and WMI thermal-zone queries (about 10 ms per call).

## Documentation

| English | Español |
|---|---|
| [Start here](https://github.com/rscluster/sinf/blob/main/docs/en/README.md) | [Empieza aquí](https://github.com/rscluster/sinf/blob/main/docs/es/README.md) |
| [Usage guide](https://github.com/rscluster/sinf/blob/main/docs/en/usage.md) | [Guía de uso](https://github.com/rscluster/sinf/blob/main/docs/es/usage.md) |
| [API reference](https://github.com/rscluster/sinf/blob/main/docs/en/api.md) | [Referencia de la API](https://github.com/rscluster/sinf/blob/main/docs/es/api.md) |
| [Architecture](https://github.com/rscluster/sinf/blob/main/docs/en/architecture.md) | [Arquitectura](https://github.com/rscluster/sinf/blob/main/docs/es/architecture.md) |
| [Structural conventions](https://github.com/rscluster/sinf/blob/main/docs/en/structure.md) | [Convenciones estructurales](https://github.com/rscluster/sinf/blob/main/docs/es/structure.md) |
| [Security](https://github.com/rscluster/sinf/blob/main/docs/en/security.md) | [Seguridad](https://github.com/rscluster/sinf/blob/main/docs/es/security.md) |
| [Features and platforms](https://github.com/rscluster/sinf/blob/main/docs/en/features.md) | [Features y plataformas](https://github.com/rscluster/sinf/blob/main/docs/es/features.md) |
| [PCI vendor IDs](https://github.com/rscluster/sinf/blob/main/docs/en/reference/pci-vendor-ids.md) | [IDs de vendor PCI](https://github.com/rscluster/sinf/blob/main/docs/es/reference/pci-vendor-ids.md) |
| [Domain snippets](https://github.com/rscluster/sinf/blob/main/docs/snippets/system.md) | [Snippets por dominio](https://github.com/rscluster/sinf/blob/main/docs/es/snippets/system.md) |

The rustdoc API is available at <https://docs.rs/sinf>.

## Install

```toml
[dependencies]
sinf = "0.1.3"
```

Default features: `system`, `disk`, `component`, `gpu`, `network`, `user`, `hardware`.
Extra features: `serde`, `multithread`, `apple-sandbox`, `linux-tmpfs` and `debug`.
Extended system, disk, network and process detail methods are implemented on
Linux and Android, with a native subset on Windows (memory cache, CPU identity/
topology/caches/flags/frequency/microcode, partitions, SMART health, routes,
DNS, sockets, wireless, neighbour table, link carrier/drop counters, process
priority/affinity/I/O/integrity/group SIDs/thread count, open-file list and TCP
statistics) and on macOS (power supplies, temperature sensors, network link
details, ARP/NDP neighbours, 64-bit task/thread enumeration, CPU identity and
virtualization detection). Windows hardware inventory uses SMBIOS, SetupAPI and
Win32, including battery class details, ACPI thermal trip points, PCIe link
properties and NUMA node. The new power supply, hwmon, network, process, cgroup,
PCIe and virtualization details follow the platform matrix above. Unsupported
fields return basic values, empty collections or `None`.

## Quick start

```rust,ignore
use sinf::system::{RefreshKind, System};

let mut sys = System::new_with_specifics(RefreshKind::everything())?;
sys.refresh_all();
```

Values based on differences, such as CPU or network usage, require two refreshes.
Keep one `System` instance for the lifetime of your program.

See the [usage guide](https://github.com/rscluster/sinf/blob/main/docs/en/usage.md),
the [system guide](https://github.com/rscluster/sinf/blob/main/docs/snippets/system.md) and the
[API reference](https://github.com/rscluster/sinf/blob/main/docs/en/api.md) for the complete API.

## Feature overview

| Feature | Default | Adds |
|---|---|---|
| `system` | yes | System, CPU identity/details, memory, processes (limits, capabilities, cgroups), topology, pressure and virtualization |
| `disk` | yes | Disks, mounts, partitions, health, inodes and I/O |
| `component` | yes | Temperature and component sensors |
| `gpu` | yes | GPU identity, usage and memory |
| `network` | yes | Interfaces, addresses, traffic, link details, ARP/NDP neighbours, routes, DNS, sockets and wireless |
| `user` | yes | Local users and groups |
| `hardware` | yes | Firmware, SMBIOS memory slots, PCI/PCIe, USB, power supplies, sensors, displays and storage |
| `serde` | no | Serialization/deserialization of supported types |
| `multithread` | no | Parallel refresh and detail collection with `rayon` on all backends |

## Quality and security

- Public API modules forbid `unsafe`.
- OS access is isolated behind platform/FFI wrappers.
- DMI, EDID, `/proc/<pid>/stat` and `/proc/diskstats` parsers have fuzz targets.
- Security workflow runs on every push/PR to `main` and monthly: `cargo audit`, `cargo deny`, security tests and fuzzing.
- CI runs on Linux, Windows, macOS, iOS simulator, FreeBSD and NetBSD.

See [SECURITY.md](https://github.com/rscluster/sinf/blob/main/SECURITY.md) for reporting and scope.

## Community

- [Contributing](https://github.com/rscluster/sinf/blob/main/CONTRIBUTING.md)
- [Code of Conduct](https://github.com/rscluster/sinf/blob/main/CODE_OF_CONDUCT.md)
- [Security policy](https://github.com/rscluster/sinf/blob/main/SECURITY.md)
- [Issues](https://github.com/rscluster/sinf/issues)
- [Pull requests](https://github.com/rscluster/sinf/pulls)

## License

GPL-3.0-or-later. See [LICENSE](https://github.com/rscluster/sinf/blob/main/LICENSE).
