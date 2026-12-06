# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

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

### Fixed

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

## [v0.1.1] - 2026-12-05

### Added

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

### Changed

- Extended system, disk, network and process APIs are implemented on Linux and
  Android. Other platforms return basic values, empty collections or `None`;
  Windows/macOS/FreeBSD/NetBSD task enumeration is implemented but cross-target
  compilation and runtime validation are still pending. Native SMART reads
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

### Fixed

- PCI addresses are reported only for real PCI/PCIe network devices; USB,
  platform and virtual interfaces no longer inherit a misleading address.
- Network inventory correctly handles `/sys/class/net` entries whose `device`
  link is absent or points to a non-PCI bus.
- `/proc/diskstats` parsing now reads the complete counter set instead of only
  sectors, and tolerates short or malformed lines.
- Extended collectors degrade to `None` or empty data when `/proc` or `/sys`
  entries are missing or unreadable.

### Security

- Native SMART access requires root or `CAP_SYS_ADMIN`; the ioctls used are
  read-only and non-destructive. Unprivileged callers automatically fall back
  to sysfs health data.
- Do not run this crate from a setuid/setgid binary or expose it through a
  long-lived privileged daemon. Keep privilege elevation explicit and scoped to
  trusted code paths.

### Documentation

- Updated the README feature table and platform notes; updated the English and
  Spanish API, features and serde guides; added a hardware network-device
  snippet.
- Documented extended memory/CPU/disk/network/process APIs, task availability,
  `thread_kind` semantics, Linux/Android platform limitations and multithread
  behavior.
- Updated the structural conventions in English and Spanish with the new
  per-platform `ffi/<domain>.rs` layout and the final safety boundary.

[v0.1.1]: https://github.com/rscluster/sinf/compare/v0.1.0...v0.1.1

---

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
