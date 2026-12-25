# Architecture

## Layers

| Layer | Location | Responsibility |
|---|---|---|
| Public API | `src/system/`, `src/disk/`, `src/component/`, `src/gpu/`, `src/network/`, `src/user/`, `src/hardware/` | Feature-gated domain modules. Each one exposes its own types (`sinf::system::System`, `sinf::disk::Disks`, `sinf::hardware::Hardware`, ...). |
| Shared API types | `src/common/` | Types used by more than one domain (`DiskUsage`, `Uid`, `Gid`). |
| Platform backends | `src/platform/` | OS-specific implementations and dispatch (`linux`/Android, `apple` for macOS/iOS, `freebsd`, `netbsd`, `windows`). |
| Shared platform support | `src/platform/unix/`, `src/platform/apple/`, `src/platform/bsd/` | Code shared by several backends (libc helpers, users/groups, Apple internals, BSD sysctl helpers). |
| Support | `src/support/` (`macros`, `error`, `debug`, `utils`, `serde`, `impl_get_set`) | Cross-cutting helpers. |

Every domain folder is independent: disabling its Cargo feature removes the
whole module, so a problem in one domain cannot affect the others.

## Module flow

```text
src/lib.rs
  ├── pub mod system;        // feature = "system"
  ├── pub mod disk;          // feature = "disk"
  ├── pub mod hardware;      // feature = "hardware"
  ├── pub mod component;     // feature = "component"
  ├── pub mod gpu;           // feature = "gpu"
  ├── pub mod network;       // feature = "network"
  ├── pub mod user;          // feature = "user"
  ├── pub mod common;        // shared types
  ├── pub mod prelude;       // convenience re-exports
  └── mod platform;          // cfg_select! picks a backend as `crate::sys`
        ├── linux/
        ├── freebsd/
        ├── netbsd/
        ├── windows/
        ├── apple/           // macOS + iOS
        ├── bsd/             // shared FreeBSD/NetBSD helpers
        └── unix/            // shared Unix helpers
```

`src/platform/mod.rs` exposes the selected backend as `crate::platform::sys`.

The `src/` root contains only `lib.rs` and `prelude.rs`; everything else lives in domain, platform or support folders.
The public domain modules call into `sys` and stay OS-independent.

Large backends are split by responsibility:

- `linux/process/`: `inner`, `refresh`, `details`, `extra`, `network`, parser helpers, GPU fdinfo scan, `status`, `tests`.
- `linux/system/`: `inner` (refresh logic), `info` (`/proc`, os-release), `cpu_details/{mod,identity,parallel,sensors,topology}`, `memory_details/{mod,edac,numa,pressure,zram}`, `virtualization`, `tests`.
- `linux/cgroup/`: `details`, `limits`, `parse`, `types`, `tests`.
- `linux/cpu/`: `cpuinfo` parsing, ARM tables, `tests`.
- `linux/motherboard/`: `dmi` and `device_tree` readers.
- `linux/network/`: `details`, `nl80211`, `state`, `sysfs`, `wireless`, `neighbors`, `tests`.
- `linux/utils/`: `fs` and `parse` helpers.
- `gpu/`: `device`, `gpus`, `pci`, and `vendor/` (lookup + ranged `ids/`).
- `linux/gpu/`: `sysfs` helpers, `nvidia`, `vulkan`.
- `linux/hardware/`: `dmi`, `pci`, `usb`, `battery`, `sensor`, `display`, `storage`.
- `linux/component/`: `helpers` (hwmon parsing), `tests`.
- `linux/disk/`: `helpers` (device/mount parsing), `stats` (/proc/diskstats), `tests`.
- `apple/`: `cpu/{brand,frequency,usage}`, `disk/{inner,list,new,tests}`,
  `gpu/{info,inner,pci}`, `process/{inner,status}`,
  `system/{cpu,cpu_details,memory,process,info_methods,virtualization}`,
  `ffi/{disk,gpu,io_kit,mach,network,objc,power,process,system,users}`, and
  `sandbox/` for restricted stubs. Disk volume keys and property dictionaries
  are exposed by `VolumeKey`/`VolumeProperties` in `ffi/disk.rs`.
- `apple/macos/`: `component/{arm/{client,sensor},x86/{io_service,smc}}`,
  `ffi/{cpu,disk,hid,smc,system}`, `hardware/{mod,power}`,
  `network.rs` (link details and neighbours), and
  `process/{accessors,cpu,info,list,lifecycle,tasks,update}`.
- `bsd/`: `sysctl`, `network/{data,state}`, shared `component`, `gpu`,
  `system_common`, and the shared `network_data` core.
- `freebsd/disk/`, `netbsd/disk/`: `inner`, `io`, `list`, `values`
  (plus `geom` on FreeBSD).
- `freebsd/utils/`, `netbsd/utils/`: `sysctl`, `strings`, and OS-specific
  `kenv` or `process` helpers.
- `linux/`: `cpu/{wrapper,values,inner,frequency,topology}`,
  `system/{cpu,memory,process,state,info,info_methods}`.
- `windows/`: `cpu/{mod,topology}`, `disk/{details,enumerate,inner}`,
  `ffi/{disk_details,handles,network_details,power,tcp_stats,wireless}`,
  `ffi/smbios/{table,types}`, `gpu`, `hardware/`, `network/{details,table}`,
  `process/{accessors,extra,gpu,inner,lifecycle,params,tasks}`,
  `system/{cpu,cpu_details,info,inner,memory,memory_details,process}`,
  `users/{groups}`, and the Windows `parallel` rayon helper.
- `platform/network_data/`: shared counters and snapshots for every backend.
- API domains: `system/{core,cpu,cpu_info,memory_info,process,process_ext,cgroup_info,virtualization,...}`, `disk/{drive,disks,kind}`, `component/{sensor,components}`, `network/{data,details,state,networks}`, `hardware/{battery,firmware,pci,sensor,...}`, `user/{account,group,users,groups}`.
- `support/`: `error.rs`, `debug/` (per domain), `macros`, `utils`, `serde`,
  `impl_get_set`.
- `windows/process/`, `windows/system/`, `apple/system/`, `apple/macos/process/`,
  `freebsd/system/`, `netbsd/system/`: `inner` (impl blocks) + tests.

## Platform domains

Each backend implements the same domain split:

- `system`, `process`, `cpu`
- `disk`, `component`, `gpu`
- `network`
- `users`, `groups`
- `motherboard`, `product`
- `hardware` (Linux, Windows and partial macOS backend; stubbed on other
  platforms)

### Apple/macOS backend

- Disk volume keys and CoreFoundation dictionaries are encapsulated by
  `VolumeKey`/`VolumeProperties` in `platform/apple/ffi/disk.rs`; the `disk/`
  modules only see plain Rust values.
- `VolumeUrl` owns the retained `CFURL` inside the FFI layer. IOKit disk keys
  and IOPlatform properties live under `platform/apple/macos/ffi/` and
  `platform/apple/ffi/io_kit.rs`.
- IOKit.ps power-source dictionaries are converted to plain Rust values in
  `platform/apple/ffi/power.rs`; mapping and classification live in
  `platform/apple/macos/hardware/power.rs`. macOS network link details and
  routing-table neighbours are fetched through `platform/apple/ffi/network.rs`
  and mapped in `platform/apple/macos/network.rs`.
- Under `multithread`, macOS and Linux process refresh update existing entries
  through disjoint `&mut Process` references collected from the map and create
  new processes without touching it. No worker receives a shared `&mut HashMap`.
  `apple-sandbox` keeps process refresh sequential.
- The `platform/apple/ffi/concurrency.rs` and `platform/linux/ffi/concurrency.rs`
  helpers were removed.

## Feature gating

`Cargo.toml` features select which domains are compiled. See
[features.md](features.md).

## Adding a platform

1. Create `src/platform/<name>/` with the domain modules.
2. Register it in `src/platform/mod.rs` with `cfg_select!`.
3. Provide the `sys` alias so the domain modules can reach it.
Unsupported targets fail at compile time with `compile_error!`.
