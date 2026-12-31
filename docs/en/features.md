# Features and platforms

## Cargo features

| Feature | Default | Purpose |
|---|---|---|
| `hardware` | yes | Hardware inventory: firmware, SMBIOS memory slots, PCI/PCIe, USB, power supplies, sensors, displays and storage. |
| `component` | yes | Hardware components and sensors. |
| `disk` | yes | Disks and disk usage. |
| `gpu` | yes | GPU information. |
| `network` | yes | Network interfaces, traffic, link details and neighbours. |
| `system` | yes | System, CPU, memory, processes, cgroups and virtualization. |
| `user` | yes | Users and groups. |
| `serde` | no | `Serialize`/`Deserialize` for public types. |
| `multithread` | no | Parallel refresh and extended detail collection with `rayon`. |
| `apple-sandbox` | no | Avoid Apple-restricted APIs. |
| `linux-tmpfs` | no | Include tmpfs mount points in the disk list. |
| `debug` | no | Extra debug output (`sinf_debug!`). |
| `fuzzing` | no | Hidden helpers for the `fuzz/` harness; not a public API. |

Example:

```bash
cargo build --no-default-features --features system,disk
```

## Supported platforms

| Platform | Backend |
|---|---|
| Linux / Android / Raspberry Pi | `src/platform/linux` |
| macOS / iOS | `src/platform/apple` (shared) |
| FreeBSD | `src/platform/freebsd` |
| NetBSD | `src/platform/netbsd` |
| FreeBSD + NetBSD helpers | `src/platform/bsd` |
| Windows | `src/platform/windows` |

Hardware inventory is implemented by the Linux backend on Linux and Android
(best effort on Android), by the Windows backend, and partially on macOS
(IOKit.ps power supplies/batteries and SMC/HID temperature sensors); iOS,
FreeBSD and NetBSD return `Error::Unsupported`.

Unsupported targets are rejected at compile time with a clear error.

## Platform notes

- **Selective snapshots**: `Hardware::new_with_specifics(HardwareRefreshKind)` loads only the selected inventory sections; `Networks::new_with_refreshed_addresses()` returns interface names, MAC addresses and IP networks; `Gpus::new_with_refreshed_names()` returns vendor/model names; `Gpus::new_with_refreshed_list_without_vulkan()` adds AMD sysfs/NVIDIA NVML data without loading Vulkan. `Components::refresh_temperatures()` updates temperatures without rescanning sysfs, and `System::process_network_usages(&pids)` batches TCP usage queries. Linux and Android use the optimized paths, macOS honors the selective hardware loaders, and other backends fall back to the full constructors.
- **Linux containers and WSL** may not expose the host's `hwmon`/`thermal`
  devices; component results can be empty or differ from the host.
- **Apple sandbox**: use `apple-sandbox` to avoid restricted APIs in App Store
  builds. On macOS it stubs process enumeration, signals and component sensors;
  memory, CPU, network and IOKit.ps power-source data remain available.
- **Apple multithread**: on macOS, `multithread` uses `rayon` for process
  refresh; `apple-sandbox` keeps it sequential. Network mounts are filtered by
  `MNT_LOCAL` before any CoreFoundation property query.
- **Raspberry Pi**: cross-compilation is usually faster than building on the
  device. See [CONTRIBUTING.md](../../CONTRIBUTING.md#cross-compilation-raspberry-pi-example).
- **Hardware inventory** is implemented by the Linux backend on Linux and
  Android (best effort on Android), by the Windows backend (SMBIOS, SetupAPI
  and Win32), and partially on macOS (IOKit.ps power supplies/batteries and
  SMC/HID temperature sensors when `component` is enabled). Windows leaves
  firmware sections empty when the hypervisor omits them; macOS leaves
  firmware, PCI, USB, display and storage sections empty. iOS, FreeBSD and
  NetBSD return `Error::Unsupported`.
- **Extended system, disk, network and process details** are implemented on
  Linux and Android. This includes zram, NUMA, PSI, CPU identity/topology,
  partitions, disk health/SMART, power supplies (batteries, UPS, mains, USB and
  wireless), hwmon sensors with thresholds, humidity, energy and read-only PWM,
  network link details and ARP/NDP neighbours, routes, DNS, sockets, wireless,
  process limits/capabilities/seccomp/OOM scores/supplementary groups/thread
  count/cgroup path, detailed cgroup v2 information (v1 best effort), SMBIOS
  memory slots, PCIe link speed/width, NUMA node, IOMMU group, virtualization
  and container detection, namespaces and security labels. Native SMART fields
  normally require root or equivalent raw-device access. Windows implements a
  native subset: memory cache, CPU flags/topology/caches/frequency, CPU identity
  and microcode, virtualization detection, power-scheme governor/minimum
  frequency, partitions, disk health/SMART, mount options, I/O counters, routes,
  DNS, TCP/UDP sockets, wireless (WLAN), ARP/NDP neighbours, link carrier/drop
  counters, SMBIOS memory slots (including empty slots), PCIe link properties
  and NUMA node, process priority/nice/affinity/I/O/open-file list (per process
  and batched), cached route/DNS lookups, names-only GPU enumeration through
  DXGI, token integrity level, token group SIDs, thread count and TCP extended
  statistics, plus battery-class power supply details and ACPI thermal trip
  points. macOS implements power supplies/batteries, temperature sensors,
  network link details (`carrier`, drops, multicast, collisions), ARP/NDP
  neighbours, 64-bit
  `tasks()`/`thread_count()`, CPU identity (`vendor_id`, `model_name`, and on
  Intel Macs family/model/stepping/microcode) and hypervisor detection.
  Unsupported fields return basic values, empty collections or `None`. iOS,
  FreeBSD and NetBSD return the basic fallback.
- **Process network usage** is TCP-only. Linux/Android read `TCP_INFO`; Windows
  uses TCP extended statistics, where byte collection normally requires
  administrator privileges. UDP and Unix socket traffic are not included.
- **Windows-specific performance notes:** CPU usage uses
  `NtQuerySystemInformation(SystemProcessorPerformanceInformation)` deltas
  rather than PDH; `Gpus::new()` and `Gpus::new_with_refreshed_names()` skip
  the PDH GPU-engine query (created lazily by the first full `refresh()`);
  `System::open_files_lists(&pids)` reads the handle table once for several
  processes; `Process::thread_count()` is cheap while `Process::tasks()` scans
  the system thread list per PID; `Networks::routes_cached()` and
  `dns_servers_cached()` cache until the next refresh; `Components::refresh()`
  and `System::cpu_details()` include WMI/power-scheme queries of a few
  milliseconds, so a slower cadence is reasonable there. `Process::status()`
  reports `Run` and `start_time()` is `0` for processes that cannot be opened.
