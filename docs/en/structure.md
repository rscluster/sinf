# Structural conventions

This document is the reference for where code goes and how it is split. The
goal is that a change in one domain or backend does not require touching the
others.

## Directory map

```text
src/
├── lib.rs              # crate attributes, public module wiring, Error re-export
├── internal/           # crate-only helpers
│   ├── reexports.rs    # backend-facing re-exports
│   ├── fuzzing.rs      # hidden fuzzing helpers (Linux + fuzzing feature)
│   └── tests.rs        # crate-level compatibility tests
├── prelude.rs          # convenience re-exports only
├── common/             # types shared by several domains (DiskUsage, Uid, Gid)
├── component/          # public API: Component, Components
├── disk/               # public API: Disk, Disks, DiskKind, DiskRefreshKind
├── hardware/           # inventory: firmware, PCI, USB, power, sensors, displays, storage
├── gpu/                # public API: Gpu, Gpus, PCI + vendor data
├── network/            # public API: Networks, NetworkData, addresses
├── system/             # public API: System, Process, Cpu, Pid, refresh kinds
├── user/               # public API: User, Group, Users, Groups
├── support/            # internals: error, debug/, macros, utils, serde
└── platform/           # OS backends, selected as `crate::sys`
    ├── mod.rs          # cfg_select! dispatch
    ├── linux/          # Linux + Android
    ├── freebsd/  netbsd/
    ├── windows/
    ├── unix/           # shared Unix helpers (users, groups, errno, utils)
    ├── bsd/            # shared FreeBSD/NetBSD helpers
    └── apple/          # shared macOS/iOS internals + platform overrides
```

## Backend layout

Platform modules are hierarchical and split by responsibility:

- `apple/`: logic in `cpu/`, `disk/{inner,list,new,tests}`, `gpu/`, `process/`,
  `system/`, `users.rs`; raw bindings in
  `ffi/{disk,gpu,io_kit,mach,network,objc,power,process,system,users}.rs` and
  `macos/ffi/{cpu,disk,hid,smc,system}.rs`; `sandbox/` for restricted stubs.
  Disk volume key/property accessors live in `ffi/disk.rs`
  (`VolumeKey`/`VolumeProperties`). macOS adds `macos/hardware/{mod,power}.rs`
  (IOKit.ps power sources) and `macos/network.rs` (link details and ARP/NDP
  neighbours).
- `bsd/`: shared `component`, `gpu`, `network`, `system_common`, plus
  `ffi/{system,process}.rs`.
- `freebsd/`, `netbsd/`: domain logic in `disk/`, `network`, `process`,
  `system/`, `cpu`; raw sysctl/kvm/ioctl bindings in `ffi/{disk,network,process,system,utils}.rs`.
- `linux/`: logic in `cpu/`, `disk/`, `gpu/` (`names`, `nvidia`, `sysfs`, `vulkan`), `network/` (`addresses`, `details`, `nl80211`,
  `state`, `sysfs`, `wireless`, `neighbors`, `tests`), `process/` (`details`,
  `extra`, `gpu`, `inner`, `network`, `refresh`, `status`, `tests`), `system/`
  (`cpu_details`, `memory_details`, `virtualization`, `inner`, `info`,
  `info_methods`, `state`, `tests`), `cgroup/` (`details`, `limits`, `parse`,
  `types`, `tests`), `hardware/`; raw bindings in `ffi/{disk,netlink,process,smart,system,text,wireless}.rs`
  and `ffi/gpu/`.
- `windows/`: logic in `component/`, `cpu/`, `disk/` (`details`, `enumerate`,
  `inner`), `gpu/`, `hardware/`, `network/` (`details`, `table`), `process/`
  (`extra`, `tasks`), `system/` (`cpu_details`, `memory_details`), `users/`,
  plus the Windows-only `parallel` module; raw Win32/COM/WMI/SMBIOS bindings in
  `ffi/{component,cpu,cpu_times,disk,disk_details,gpu,handle,handles,network,network_details,power,process,sid,system,tcp_stats,user,wireless}.rs`
  and `ffi/smbios/`.
- `network_data/`: shared interface counters and snapshots used by every backend.
- `gpu/vendor/`: lookup plus `ids/` ranges (`below_1000`, `range_*`).

`docs/` never contains build-critical code. Usage guides live in
`docs/snippets/`; architecture, structure and API references live in
`docs/en/` and `docs/es/`.


## Where to find things

| You are looking for | File |
|---|---|
| Public module wiring | `src/lib.rs` |
| Internal re-exports | `src/internal/reexports.rs` |
| Fuzzing helpers | `src/internal/fuzzing.rs` |
| Crate-level tests | `src/internal/tests.rs` |
| Public re-exports | `src/prelude.rs` |
| System/process/CPU API | `src/system/` |
| Disk, component, GPU, network, user, hardware API | `src/{disk,component,gpu,network,user,hardware}/` |
| Shared IDs and usage types | `src/common/` |
| Linux OS wrappers | `src/platform/linux/ffi/{system,disk,netlink,wireless,smart,process}.rs` |
| Linux GPU bindings | `src/platform/linux/ffi/gpu/` |
| Unix network wrappers | `src/platform/unix/ffi/network.rs` |
| Windows network wrappers | `src/platform/windows/ffi/{network,network_details,wireless}.rs` |
| Windows disk wrappers | `src/platform/windows/ffi/{disk,disk_details}.rs` |
| Windows CPU times / process handles / TCP stats / power | `src/platform/windows/ffi/{cpu_times,handles,tcp_stats,power}.rs` |
| Batch open-file query | `src/system/open_files.rs` |
| Windows hardware inventory | `src/platform/windows/hardware/` |
| Windows parallel helper | `src/platform/windows/parallel.rs` |
| Apple/BSD FFI bindings | `src/platform/<os>/ffi/` |
| Apple disk volume FFI | `src/platform/apple/ffi/disk.rs` |
| Apple power source FFI | `src/platform/apple/ffi/power.rs` |
| Apple process FFI | `src/platform/apple/ffi/process.rs` |
| macOS platform FFI | `src/platform/apple/macos/ffi/` |
| macOS hardware inventory | `src/platform/apple/macos/hardware/` |
| macOS network details and neighbours | `src/platform/apple/macos/network.rs` |
| macOS parallel process refresh | `src/platform/apple/system/process.rs` |
| Linux parallel process refresh | `src/platform/linux/process/refresh/mod.rs` |
| Linux process limits/capabilities/cgroup path | `src/platform/linux/process/details.rs` |
| Linux cgroup details | `src/platform/linux/cgroup/details.rs` |
| Linux network neighbours | `src/platform/linux/network/neighbors.rs` |
| Linux virtualization detection | `src/platform/linux/system/virtualization.rs` |
| Public cgroup and virtualization types | `src/system/cgroup_info.rs`, `src/system/virtualization.rs` |
| Windows SMBIOS parsing | `src/platform/windows/ffi/smbios/` |
| PCI vendor IDs | `src/gpu/vendor/ids/` |
| Error type | `src/support/error.rs` |
| Debug implementations | `src/support/debug/` |
| Unsafe implementation details | only `src/platform/**/ffi/` |
| API reference | `docs/en/api.md` |
| PCI vendor reference | `docs/en/reference/pci-vendor-ids.md` |
| Security/FFI rules | `docs/en/security.md` |

## Layer rules

| Layer | May depend on | Must not depend on |
|---|---|---|
| `lib.rs`, `prelude.rs` | public modules, `support::Error` | platform internals |
| domain modules (`system`, `disk`, ...) | `common`, `support`, `crate::sys` | other domains |
| `common` | `support` | domains or platform backends |
| `platform::*` | `support`, `common`, shared platform modules | public domain modules |
| `support` | std, optional external crates | domains or platform backends |

Each domain is behind its Cargo feature. A domain must compile with only its
own feature enabled; never reference a type from another optional domain unless
it lives in `common` or is re-exported by `crate::sys`.

## File split rules

- `mod.rs` is wiring only: `mod` declarations, visibility and re-exports.
- Public API: one type per file when the domain has several types
  (`sensor.rs`, `drive.rs`, `kind.rs`, `account.rs`, `group.rs`, ...).
- Collections (`Users`, `Groups`, `Disks`, `Components`, `Gpus`) use the
  `impl_collection_*!` macros for `Deref`/`DerefMut`/`IntoIterator`.
- Platform backends use:
  - `mod.rs`: exposed module and `cfg_select!` wiring.
  - `inner.rs`: `impl` blocks over `*Inner` types.
  - `helpers.rs` / `parse.rs` / `stats.rs`: pure helpers by responsibility.
  - `tests.rs`: unit tests.
- Split a file when it passes roughly 500–600 lines or mixes two
  responsibilities. Data tables are split by range, as in
  `gpu/vendor/ids/range_*`.
- Prefer exact names: `error.rs` for one error type, `sysctl.rs` for sysctl
  wrappers, `network/` for network code, `sandbox/` for restricted Apple
  stubs.
- Keep the shared Apple implementation in `platform/apple/`. It is used by
  both macOS and iOS; duplicating it would create two sources of truth.


## FFI safety boundary

Public domain modules (`system`, `disk`, `component`, `gpu`, `network`, `user`,
`hardware`, `common`) use `#![forbid(unsafe_code)]`. All OS access is behind
safe `platform` wrappers. All `unsafe` blocks live under
`src/platform/**/ffi/` and must not expose raw pointers, unvalidated lengths or
borrowed foreign handles. Linux uses `platform/linux/ffi/<domain>.rs` for raw
syscalls, ioctls and loaded symbols, while orchestration and parsing stay in
`platform/linux/<domain>/`. Shared Unix and Windows network wrappers live in
`platform/unix/ffi/network.rs` and `platform/windows/ffi/network.rs`.

Shared primitives (RAII handles, checked buffers, string conversion) live in the
platform modules; each wrapper returns its own concrete type instead of a
single generic response type.

On Apple, domain modules never import CoreFoundation or IOKit types: disk
volume metadata is exposed through `VolumeProperties`/`VolumeUrl`, and
`macos/ffi/` re-exports only plain Rust values. On Apple and Linux, process
refresh under `multithread` parallelizes disjoint `&mut Process` entries
instead of sharing a mutable map; `apple-sandbox` keeps it sequential.

## Dependency policy

- Keep the default dependency graph as small as possible: the Linux default
  build currently depends only on `libc`.
- Do not add a crate for something the standard library or the OS API can do
  directly. Prefer direct file reads, `libc` calls, Win32 and IOKit calls.
- Optional dependencies must be behind features and off by default
  (`serde`, `multithread`).
- Avoid wrapper crates in refresh/read paths; macros are compile-time and must
  expand to direct field access or direct calls.
- Dev-dependencies are allowed for tests and benchmarks only.
- Any new dependency must justify its binary size, compile time, MSRV,
  maintenance cost and why std/OS APIs are insufficient.

## Visibility rules

- Public API types: `pub`.
- Backend internals: `pub(crate)` only when another backend or domain needs
  them; otherwise `pub(super)`.
- No wildcard imports in new code. Wildcard re-exports are only allowed in
  `prelude`, `mod.rs` wiring, and the documented `support` hubs.
- `*Inner` types are implementation details and never appear in public
  signatures.

## Documentation rules

- Put usage guides in `docs/snippets/<domain>.md` and include them on the main
  type with `#[doc = include_str!("...")]`.
- Method docs describe the contract and semantic caveats in a few lines.
- Platform matrices, identifier formats and long examples belong in the guide,
  not in every method.
- Examples in guides use `rust,ignore`; they are documentation, not doctests.
- Runnable examples live in `tests/test.rs`; compile-failure cases are covered
  by unit tests or `trybuild` if they are added.
- There is no per-file license header; the license lives in `LICENSE`.
- Comments and doc comments are at most two lines; keep one line whenever the
  contract is obvious.

## Feature rules

- Domain features: `component`, `disk`, `gpu`, `network`, `system`, `user`.
- Cross-cutting features: `serde`, `multithread`, `debug`.
- Every domain must pass
  `cargo check --no-default-features --features <domain>`.
- Unsupported targets fail at compile time with `compile_error!`.

## Adding a domain

1. Create `src/<domain>/mod.rs` with the public types and re-exports.
2. Add the feature to `Cargo.toml` and the `pub mod` gate in `lib.rs`.
3. Add `*Inner` plus the `impl` in `platform/<os>/<domain>.rs`.
4. Unsupported targets fail at compile time with `compile_error!`.
5. Add a guide in `docs/snippets/<domain>.md` and a test in `tests/`.
6. Verify the isolated feature build and the full matrix.

## Adding a platform

1. Create `src/platform/<os>/` with domain modules.
2. Register it in `src/platform/mod.rs` with `cfg_select!` and expose `sys`.
3. Reuse `platform/unix`, `platform/bsd` or `platform/apple` when the code is
   genuinely shared.
4. Add CI coverage for the new target.

## Review checklist

- Does the change belong to a domain, `common`, `support` or `platform`?
- Does it compile with only the affected feature?
- Is the file under the split threshold and split by responsibility?
- Are docs short in the method and detailed in the guide?
- Are comments still at most two lines?
