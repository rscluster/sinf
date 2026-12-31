# Changelog

## [v0.1.4] - 2026-12-31

### Added

- `CpuRefreshKind::min_interval()`, `with_min_interval(Duration)` and
  `without_min_interval()`: opt-in override of the Linux/Android/macOS CPU
  usage minimum update interval (`Duration::ZERO` forces an update). The
  default remains `MINIMUM_CPU_UPDATE_INTERVAL`; other backends keep their
  default.
- `System::process_network_usages(&pids)`: batch form of
  `Process::network_usage`. Linux/Android dump the TCP socket table once for
  all requested PIDs; other backends fall back to per-process queries.
- `Components::refresh_temperatures()`: refreshes only temperatures of already
  listed components without rescanning sysfs. Linux/Android reuse open sysfs
  handles and read folder metadata lazily during discovery.
- `Gpus::new_with_refreshed_list_without_vulkan()`: Linux/Android GPU list
  combining PCI/`pci.ids` names with AMD sysfs and NVIDIA NVML data without
  loading Vulkan; Vulkan-dependent GPUs keep names with `None` usage/memory.
  Its `refresh()` stays in no-Vulkan mode. Other backends fall back to the
  full constructor.
- `System::open_files_lists(&pids)`: batch open-file query for several
  processes. Windows reads the system handle table once and resolves each
  requested process's disk handles (omitting processes it cannot open); Linux
  and Android delegate to `Process::open_files_list` per PID; other platforms
  return an empty map.
- `Networks::routes_cached()` and `Networks::dns_servers_cached()`: cache the
  first result after each `refresh()`. Windows uses the cache to avoid
  repeating the routing/DNS queries (`dns_servers()` costs a few milliseconds
  per call there); other platforms behave like `routes()`/`dns_servers()`.
- Documented Windows-specific notes in README, `docs/en|es/features.md`,
  `docs/en|es/api.md` and the GPU snippets: per-processor CPU times, cheap
  `thread_count()` vs slow `tasks()`, `Process::status()` always `Run`,
  `start_time()` 0 when the process cannot be opened, and the WMI/power-scheme
  costs of `Components::refresh()` and `System::cpu_details()`.

### Changed

- Linux process refresh no longer reads `/proc/<pid>/status` for every process
  on every refresh: user/group IDs are read lazily via `openat` only when a
  process needs them (`OnlyIfNotSet` for new processes or `Always`), while
  explicit PID refreshes still use status for task detection. RSS/VSZ come from
  the already-parsed `stat` fields instead of a separate `statm` open.
- Linux `Networks::connections()` parses its five `/proc/net/*` sources with
  allocation-free field parsing and concurrent reads while preserving source
  order.
- Linux `System::cpu_details()` reads `/proc/cpuinfo` once for both CPU
  identity and feature flags.
- macOS process refresh skips argument/thread syscalls when the refresh kind
  does not request them and reads `KERN_PROCARGS2` with a single sysctl (with
  large-buffer fallback). `CpuRefreshKind::min_interval` is honored on macOS
  for CPU and process sampling; macOS hardware-specific loaders honor
  `HardwareRefreshKind` and avoid redundant sensor serial reads.
- Windows CPU usage is sampled from
  `NtQuerySystemInformation(SystemProcessorPerformanceInformation)` deltas
  instead of PDH `% Idle Time` counters, removing the ~650 ms one-time PDH
  initialization for CPU usage. The first usage refresh records the baseline;
  values stay `0..=100` per core and globally. The public API is unchanged and
  the PDH `Query` remains for per-process GPU usage.
- Windows GPU enumeration creates the PDH GPU-engine query lazily on the first
  full `refresh()`. `Gpus::new()` no longer touches PDH, and
  `Gpus::new_with_refreshed_names()` now lists DXGI adapters without memory or
  usage detail (matching its documented contract and the Linux/Android
  names-only path) instead of falling back to the full list.

## [v0.1.3] - 2026-12-26

### Added

- `DiskRefreshKind::fast_storage()`, `with_fast_storage()` and `without_fast_storage()`: opt-in macOS fast path for `storage` that uses `kCFURLVolumeAvailableCapacityKey` instead of the expensive important-usage key. Disabled by `default()` and `everything()`; ignored on other platforms.
- `HardwareRefreshKind` and `Hardware::new_with_specifics()`: additive section selection for hardware inventory. Linux loads only the requested sections; Windows, macOS and stub backends keep the full `Hardware::new()` behavior.
- `Networks::new_with_refreshed_addresses()`: additive address-only network refresh returning interface names, MAC addresses and IP networks. Linux/Android use a single `getifaddrs` pass without sysfs counters or wireless refresh; other platforms fall back to `Networks::new_with_refreshed_list()`.
- `Gpus::new_with_refreshed_names()`: additive name-only GPU refresh. Linux/Android resolve display-class PCI devices and `pci.ids` names without NVML/Vulkan initialization; other platforms fall back to `Gpus::new_with_refreshed_list()`.

### Changed

- macOS disk listing now filters browsable volumes with cheap base properties before requesting capacity keys, reuses capacities for volumes sharing a device, and supports the opt-in fast capacity path; all exposed disk fields keep the same values.
- Windows backend optimizations without API or output changes: hardware inventory enumerates only the PCI and USB bus enumerators once (shared by the PCI and USB loaders) and reads only the properties each loader consumes; network refresh reuses one `GetIfTable2` snapshot, reads unicast IP networks with `GetUnicastIpAddressTable` (avoiding the ~15 ms cold-start cost of `GetAdaptersAddresses`) and MAC addresses from the already-fetched rows, and skips the WLAN API when no 802.11 adapter is present; `cpu_details` skips power-scheme and frequency queries when the CPU list is empty.

## [v0.1.2] - 2026-12-19

### Added

- Power supply inventory via `Hardware::power_supplies` (`PowerSupply`, `PowerSupplyKind`) for batteries, UPS devices, mains, USB and wireless supplies with charge, energy, power, voltage, current, health, cycle and temperature fields.
- Extended hwmon sensors: `Sensor::min`, `Sensor::alarm`, humidity, cumulative energy and read-only PWM values in `SensorKind`.
- Network link details (`duplex`, `carrier`, `carrier_changes`, dropped/multicast/collision/FIFO counters) and ARP/NDP neighbour discovery via `Networks::neighbors`.
- Process details: resource limits, capabilities, seccomp mode, `no_new_privs`, OOM scores, supplementary groups, thread count, cgroup path and detailed cgroup information (`CGroupDetails`).
- Inventory additions: SMBIOS empty memory slots (`MemoryDevice::is_populated`), PCIe link speed/width, NUMA node and IOMMU group, CPU identity and microcode fields, and best-effort virtualization/container detection (`System::virtualization`).
- macOS native implementations: `Hardware::power_supplies`/`batteries` through IOKit.ps and temperature sensors through the SMC/HID component backend (when `component` is enabled); network link details (`carrier` from `IFF_RUNNING`, input/send queue drops, multicast and collisions from `if_data64`) and ARP/NDP `Networks::neighbors` through `NET_RT_FLAGS`/`RTF_LLINFO`; `Process::thread_count` from `proc_taskinfo.pti_threadnum` and 64-bit `Process::tasks`; CPU identity fields (`vendor_id`, `model_name`, and family/model/stepping/microcode when sysctl exposes them); `System::virtualization` via `sysctl kern.hv_vmm_present`.
- Security workflow now runs on pushes and pull requests to `main` and monthly, auditing the committed `Cargo.lock` with `cargo audit --deny warnings` and `cargo deny`; dependencies updated to the latest stable versions compatible with MSRV 1.95.

## [v0.1.1] - 2026-12-06
All notable changes to this project will be documented in this file.


### Added

- Native Windows extended information:
  - memory cache/commit details in `MemoryDetails`;
  - CPUID flags, sockets/cores, caches, per-CPU frequencies, active
    power-scheme governor and minimum frequency in `CpuDetails`;
  - disk partitions, ATA/NVMe SMART health, mount options and full I/O counters;
  - IPv4/IPv6 routes, DNS servers, TCP/UDP connections and WLAN details;
  - process priority, approximate nice value, affinity mask, I/O counters,
    token integrity level, open-file list and TCP extended statistics.
- Windows hardware inventory through SMBIOS (BIOS/board/chassis/RAM), SetupAPI
  (PCI/USB), `EnumDisplayDevices`, `GetSystemPowerStatus`, physical drives,
  network interfaces and ACPI thermal zones.
- Windows `multithread` uses `rayon` like the Unix backends. It parallelizes
  first-refresh process creation, disk volume/partition collection, network
  route/socket-table collection and independent hardware sections.
- Tests for Windows SMART/health parsing, network address/port conversion, WLAN
  channel mapping, mount flags, SMBIOS memory parsing, PCI/USB IDs, display PNP
  IDs, parallel helpers and the extended Windows API paths.

- **Extended memory details** via `System::memory_details()` (`MemoryDetails`):
  buffers, page cache, shared memory, reclaimable slab, swap, huge pages
  (total/free/reserved/surplus/size), PSI for CPU/memory/I/O
  (avg10/avg60/avg300/total), NUMA nodes with per-node memory and CPU lists,
  zram devices (disk/original/compressed/memory used/algorithm) and EDAC
  memory modules (label, location, size, type, EDAC mode, corrected and
  uncorrected errors).
- **Extended CPU details** via `System::cpu_details()` (`CpuDetails`): feature
  flags, physical socket/core topology, cache levels/kind/size/shared CPUs,
  per-CPU governor and min/max frequency, per-CPU temperature and package
  power. Temperatures map `coretemp`/PECI labels (with `k10temp`/`zenpower`
  and thermal fallback); package power uses RAPL or hwmon.
- **Disk details**: `Partition` with parent/number/start/size/read-only/mount/
  file-system/options; `Disk::partitions()`, `Disks::partitions()`,
  `Disk::health()`, `Disk::inodes()`, `Disk::mount_options()` and `Disk::io()`.
- **Native SMART health**: NVMe SMART/Health log page through
  `NVME_IOCTL_ADMIN_CMD` and ATA SMART READ DATA through `SG_IO`/
  `HDIO_DRIVE_CMD`, including healthy state, temperature, SSD wear, power-on
  hours, reallocated/pending sectors, media errors and model/serial/firmware.
  sysfs is used as the unprivileged fallback and for additional attributes and
  hwmon temperature.
- **Disk usage and I/O**: inode usage from `statvfs`, mount options, and cached
  `DiskIo` counters (read/write bytes and operations, I/O time, weighted I/O
  time) parsed from all `/proc/diskstats` fields.
- **Network details**: `Networks::routes()` for IPv4/IPv6 with destination,
  gateway, interface, metric, prefix length and flags;
  `Networks::dns_servers()`; `Networks::connections()` for TCP, TCP6, UDP,
  UDP6 and Unix sockets with endpoints, state, inode and UID;
  `NetworkData::wireless()` with SSID, signal, link quality and frequency via
  nl80211 plus wireless extensions fallback.
- **Process details**: `Process::open_files_list()`, `priority()`, `nice()`,
  `affinity()`, `io()` (`ProcessIo`), `namespaces()` (`ProcessNamespace`),
  `security_context()`, `socket_inodes()` and `network_usage()`
  (`ProcessNetwork`). TCP accounting matches socket inodes through `sock_diag`
  and `TCP_INFO` (`tcpi_bytes_received`/`tcpi_bytes_acked`).
- **Task/thread enumeration** on Windows, macOS, FreeBSD and NetBSD
  (`Process::tasks()`), cached per process; `thread_kind` is documented as
  Linux/Android-only.
- **Hardware network correlation**: `NetworkBusType`, `UsbNetworkInfo` and
  `is_wireless`; USB network interfaces are matched to bus/device/vendor/
  product/serial metadata, virtual interfaces are classified, and non-network
  USB devices are never added to the network list.
- **Release workflow**: `.github/workflows/tag-release.yml` runs only on
  `main`, compares the `Cargo.toml` version with the newest `v*` tag, and
  creates an annotated tag plus a GitHub release only when the version is
  newer.
- Tests for SMART log/attribute parsing, meminfo/huge pages, hardware network
  fixtures and extended no-panic integration paths.
- `scripts/check-linux.sh`, `scripts/check-linux-32.sh` and
  `scripts/check-windows.ps1` local CI helpers.

### Changed

- Extended system, disk, network and process APIs are implemented on Linux and
  Android, with native subsets on Windows and macOS. Other platforms return
  basic values, empty collections or `None`; Windows/macOS/FreeBSD/NetBSD task
  enumeration is implemented, with macOS runtime-validated. Native SMART reads
  cannot be exercised without privileges.
- `multithread` now also parallelizes IPv4/IPv6 route reads, socket-table
  parsing, hardware inventory sections, CPU details (32+ CPUs) and partition
  collection (32+ entries), in addition to the existing process and CPU
  refresh parallelism. Small workloads stay sequential to avoid thread
  overhead.
- Memory details remain sequential based on benchmark results.
- Added a shared netlink helper and cached the resolved nl80211 generic-netlink
  family ID to avoid repeated lookups.
- Disk I/O statistics are refreshed and cached with existing disk refreshes;
  `actual_device_name` is resolved for every mounted disk for partition and
  health lookups.
- New public types are re-exported from their modules and `sinf::prelude`, with
  `serde` support for the value types.
- Refactored every backend so raw FFI lives under `src/platform/**/ffi/`
  (`ffi/<domain>.rs`): extern declarations, syscalls, ioctls, handles, pointers
  and minimal conversions. Platform logic/parsing stays outside `ffi/`, and all
  public modules remain `#![forbid(unsafe_code)]`. All `unsafe` code in the
  crate is now confined to the `ffi/` directories.
- Apple/macOS backend rewired through the FFI boundary: disk volume keys and
  property dictionaries are encapsulated by `VolumeKey`/`VolumeProperties` in
  `platform/apple/ffi/disk.rs`, IOKit serial/UUID lookups moved to
  `macos/ffi/system.rs`, and `disk/properties.rs` was removed.
- macOS and Linux `multithread` process refresh now partition existing and new
  PIDs: existing entries are updated in parallel through disjoint
  `&mut Process` references collected from the map, and new processes are
  created without touching the map. The Apple and Linux
  `ffi/concurrency.rs` `UnsafeCell` helpers were removed.
  `apple-sandbox` keeps process refresh sequential.
- macOS `Pid` is 64-bit so it can hold the 64-bit thread IDs returned by
  `Process::tasks()`; other platforms keep their existing `Pid` representation.
  `NetworkDataInner::set_link_details` is compiled only on backends that use it
  (Linux, Android, Windows and macOS), avoiding `allow(dead_code)`.

### Fixed

- PCI addresses are reported only for real PCI/PCIe network devices; USB,
  platform and virtual interfaces no longer inherit a misleading address.
- Network inventory correctly handles `/sys/class/net` entries whose `device`
  link is absent or points to a non-PCI bus.
- `/proc/diskstats` parsing now reads the complete counter set instead of only
  sectors, and tolerates short or malformed lines.
- Extended collectors degrade to `None` or empty data when `/proc` or `/sys`
  entries are missing or unreadable.
- macOS process `cwd`/`root` now parse the full 1024-byte `vip_path` buffer
  (`libc` exposes it as `[[c_char; 32]; 32]` instead of a flat array), and
  `all_pids` retries instead of dropping a buffer that the kernel filled
  exactly.
- macOS disk device names are NUL-terminated before `IOBSDNameMatching`;
  missing CoreFoundation keys/values are skipped and dictionary lookups never
  pass a NULL key.
- Apple CPU tick counters are handled as unsigned values, Apple `getgrouplist`
  follows the macOS/iOS `c_int` group-ID ABI, and user/group buffers are
  bounded and initialized.
- macOS network mounts are filtered with `MNT_LOCAL` before CoreFoundation
  property queries, and individual disk refreshes run inside an autorelease
  pool.
- `apple-sandbox` builds restore the required `HashMap` import and gate
  process concurrency helpers correctly.
- Windows process command lines now use `UNICODE_STRING.Length` instead of
  reading until a NUL terminator, which corrupted the last argument.
- Windows process refresh now drops entries whose final exit code is already
  available, avoiding stale processes returned by Toolhelp snapshots.
- Windows `Process::wait` waits with `PROCESS_SYNCHRONIZE` even when the stored
  process handle is unavailable.
- `test_cmd` and `test_wait_child` are stable on Windows.
- SMBIOS parsing now skips the `RawSMBIOSData` header returned by
  `GetSystemFirmwareTable`, fixing BIOS/board/chassis/RAM extraction.
- SMBIOS type 2 parsing accepts the shorter board structure used by some
  firmwares.
- Windows Clippy `-D warnings` cleanups.
- Removed the `/tmp/sinf/model` fallback from Linux product-name detection;
  only kernel-managed DMI and device-tree paths are read.
- Linux 32-bit builds now compile: the `sg_io_hdr` size assertion follows the
  target pointer width.
- Linux `multithread` process refresh no longer aliases a shared process map.
- macOS `Process::tasks()` now returns the 64-bit thread IDs from
  `PROC_PIDLISTTHREADS` instead of `None`; added macOS tests for tasks and
  `thread_count()`.
- `apple-sandbox` tests now account for the stubbed macOS process list, disabled
  signals, sandbox memory behavior and empty process list; the macOS test suite
  passes with `--features apple-sandbox` and `--all-features`.
- macOS strict builds (`RUSTFLAGS=-Dwarnings` and Clippy `-D warnings`) no
  longer fail on the unused `NetworkDataInner::set_link_details` method.
- Fixed macOS `NetworkDataInner::set_link_details` cfg gating and added
  IOKit.ps/CoreFoundation FFI helpers for power sources in
  `platform/apple/ffi/power.rs`.

### Security

- Native SMART access requires root or `CAP_SYS_ADMIN`; the ioctls used are
  read-only and non-destructive. Unprivileged callers automatically fall back
  to sysfs health data.
- Do not run this crate from a setuid/setgid binary or expose it through a
  long-lived privileged daemon. Keep privilege elevation explicit and scoped to
  trusted code paths.
- Apple FFI hardening: CoreFoundation values are type-checked before
  conversion, NULL dictionary keys are rejected, device names are
  NUL-terminated, and process/group buffers are length-checked and capped.
- macOS and Linux parallel process refresh no longer alias `&mut HashMap`;
  workers receive disjoint `&mut Process` entries, removing the previous
  unsound `UnsafeCell` pattern.

### Documentation

- Updated the README feature table and platform notes; updated the English and
  Spanish API, features and serde guides; added a hardware network-device
  snippet.
- Documented extended memory/CPU/disk/network/process APIs, task availability,
  `thread_kind` semantics, Linux/Android platform limitations and multithread
  behavior.
- Updated the structural conventions in English and Spanish with the new
  per-platform `ffi/<domain>.rs` layout and the final safety boundary.
- Documented the Apple/macOS FFI boundary, `VolumeProperties`, filtered network
  mounts and the sound rayon process-refresh design in the English and Spanish
  architecture, structure, features and security guides.
- Documented the macOS native subset (IOKit.ps power supplies/batteries, SMC/HID
  temperature sensors, network link details and neighbours, 64-bit tasks/thread
  count, CPU identity and virtualization), updated platform matrices in the
  README and English/Spanish usage, API and features guides, and noted the
  `apple-sandbox` behavior on macOS.

[v0.1.4]: https://github.com/rscluster/sinf/compare/v0.1.3...v0.1.4
[v0.1.3]: https://github.com/rscluster/sinf/compare/v0.1.2...v0.1.3
[v0.1.2]: https://github.com/rscluster/sinf/compare/v0.1.1...v0.1.2
[v0.1.1]: https://github.com/rscluster/sinf/compare/v0.1.0...v0.1.1

---

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
