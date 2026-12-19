# serde support

Enable the optional `serde` feature to serialize snapshots and value types.
Without this feature the crate does not depend on `serde`.

```toml
[dependencies]
sinf = { version = "0.1.1", features = ["serde"] }
serde_json = "1"
```

```rust
use sinf::system::System;

if let Ok(mut sys) = System::new_all() {
    sys.refresh_all();
    println!("{}", serde_json::to_string(&sys).unwrap());
}
```

## Serialization contract

- Live snapshots implement `Serialize`: `System`, `Process`, `Cpu`, `Disk`,
  `Component`, `Gpu`, `NetworkData`, `User`, `Group`, `Motherboard` and their
  collection wrappers.
- `Hardware` and the hardware inventory types implement both `Serialize` and
  `Deserialize`.
- `Networks` is serialized as an object keyed by interface name.
- `Pid` is always a JSON number. `Uid` and `Gid` are always JSON strings.
- Unavailable values are `null`. The serializer never emits `Result` values.
  On Windows, `User.group_id` is a group SID or `null` when it cannot be resolved.
- `Disk` exposes `kind`, `id`, `name`, `file_system`, `mount_point`,
  `total_space`, `available_space`, `is_removable`, `is_read_only` and `usage`.
- `Process` includes the environment, executable, working directory and root
  path when available, plus the extended limit, capability, seccomp, OOM,
  supplementary-group, thread and cgroup fields (null where unavailable).
- `System` includes `cgroup_details` and `virtualization` in addition to the
  system and cgroup limit fields.
- `NetworkData` includes the link details and extended counter fields (null or 0
  where unavailable).

`Process`, `Disk`, `NetworkData`, `User`, `Component`, `Gpu` and the other live
snapshots are serialization-only: they contain opaque platform state and do not
implement `Deserialize`.

## Deserialization contract

These value types implement both `Serialize` and `Deserialize`:

`MacAddr`, `IpNetwork`, `InterfaceOperationalState`, `LinkDuplex`, `Neighbor`, `NeighborState`,
`PCI`, `DiskKind`, `Signal`, `ProcessStatus`, `ThreadKind`, `KillError`, `DiskUsage`, `LoadAvg`, `ProcessIo`, `ProcessNamespace`, `ProcessNetwork`, `ProcessLimit`, `ProcessLimits`, `ProcessCapabilities`, `Partition`, `DiskHealth`, `DiskIo`, `InodeUsage`, `Route`, `Connection`, `WirelessInfo`, `MemoryDetails`, `CpuDetails`, `CGroupLimits`, `CGroupDetails`, `CGroupMemory`, `CGroupCpu`, `CGroupPids`, `CGroupIo`, `VirtualizationInfo`, `Hardware`, `PowerSupply`, `PowerSupplyKind`, `Sensor`, `SensorKind` and the other hardware inventory types.

## Privacy

`Process` serialization includes `environ`, `exe`, `cwd` and `root`. These fields
can expose credentials or other sensitive host data. Redact them before writing
snapshots to logs, telemetry or shared storage.

## Stability

The JSON field names and types above are part of the public API. Changing them
requires a semver-breaking release.
