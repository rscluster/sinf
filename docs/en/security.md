# Security notes

`sinf` reads local system state through OS interfaces. It does not open
network connections, execute remote code or modify the system.

## Threat model

The main inputs are kernel-managed files and syscalls (`/proc`, `/sys`,
`sysctl`, Win32/WMI, IOKit). They are treated as potentially malformed but not
as a privilege boundary: if the kernel is compromised, the library is
compromised too.

Relevant risks:

- panic or unbounded allocation on truncated DMI/EDID/proc data;
- out-of-range identifiers (IP prefixes, MAC addresses, PIDs);
- unsafe FFI at platform boundaries;
- accidental command execution or PATH lookups;
- vulnerable or yanked dependencies;
- compromised CI actions or over-privileged workflows.

## Hardening applied

- Public domain modules use `#![forbid(unsafe_code)]`; OS access is behind safe platform wrappers.
- Apple disk FFI resolves CoreFoundation keys inside `ffi/` only, skips missing
  keys/values, rejects NULL dictionary keys and type-checks values before
  conversion. Device names are NUL-terminated before `IOBSDNameMatching`.
- Apple power-source FFI type-checks IOKit.ps CoreFoundation values before
  converting them to plain Rust data, and macOS neighbour parsing bounds-checks
  `sockaddr` lengths against the kernel-provided routing message size.
- macOS process parsing reads the full `vip_path` buffer, caps process
  arguments and group buffers. macOS and Linux refresh processes over disjoint
  `&mut Process` entries instead of sharing a mutable map.
- IP network parsing rejects prefixes outside IPv4/IPv6 ranges, including
  through serde.
- DMI tables are size-capped before parsing; EDID input is size-capped.
- Parser tests cover truncated and garbage input; DMI, EDID, proc stat and diskstats have `cargo-fuzz` targets.
- Windows process termination calls `TerminateProcess` directly instead of
  spawning `taskkill.exe`.
- Windows process file-handle enumeration duplicates handles with
  `PROCESS_DUP_HANDLE` and resolves paths with `GetFinalPathNameByHandleW`; it
  does not request additional privileges.
- Windows TCP byte statistics use `SetPerTcpConnectionEStats`, which normally
  requires administrator privileges. The library reports the socket count and
  leaves byte counters at zero when collection cannot be enabled.
- GitHub Actions run with `contents: read` by default and are pinned by commit SHA.
- The security workflow runs on every push and pull request to `main` and
  monthly. It audits the committed `Cargo.lock` as-is with
  `cargo audit --deny warnings` and
  `cargo deny check advisories bans licenses sources` (yanked crates denied),
  runs the security test suite (`cargo test --locked --features serde --test security`)
  and runs the fuzz job.
- Dependabot watches Cargo and GitHub Actions dependencies (targeting `dev`).

## Maturity and limits

Hardware inventory is implemented by the Linux backend on Linux and Android
(best effort on Android), by the Windows backend through SMBIOS, SetupAPI and
Win32, and partially by the macOS backend through IOKit.ps and SMC/HID. Windows
inventory may expose serial numbers, asset tags and monitor IDs; macOS power
supplies can expose battery serial numbers; redact them before logging. iOS,
FreeBSD and NetBSD return `Error::Unsupported`.
FFI-backed platform code still needs platform-specific review. GitHub Actions
are pinned by commit SHA.

## Reporting

See [SECURITY.md](../../SECURITY.md).
