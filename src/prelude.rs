#![forbid(unsafe_code)]

//! Convenience re-exports for common types.

#[cfg(any(feature = "system", feature = "disk"))]
pub use crate::common::DiskUsage;
#[cfg(any(feature = "user", feature = "system"))]
pub use crate::common::{Gid, Uid};
#[cfg(feature = "component")]
pub use crate::component::{Component, Components};
#[cfg(feature = "disk")]
pub use crate::disk::{
    Disk, DiskHealth, DiskIo, DiskKind, DiskRefreshKind, Disks, InodeUsage, Partition,
};
#[cfg(feature = "gpu")]
pub use crate::gpu::{Gpu, Gpus, PCI};
#[cfg(feature = "hardware")]
pub use crate::hardware::{
    Hardware, NetworkBusType, NetworkDevice, PowerSupply, PowerSupplyKind, Sensor, SensorKind,
    UsbNetworkInfo,
};
#[cfg(feature = "network")]
pub use crate::network::{
    Connection, InterfaceOperationalState, IpNetwork, IpNetworkFromStrError, LinkDuplex, MacAddr,
    MacAddrFromStrError, Neighbor, NeighborState, NetworkData, Networks, Route, WirelessInfo,
};
#[cfg(feature = "system")]
pub use crate::system::{
    CGroupCpu, CGroupDetails, CGroupIo, CGroupLimits, CGroupMemory, CGroupPids, Cpu, CpuCache,
    CpuCore, CpuDetails, CpuRefreshKind, CpuSocket, CpuState, HugePages, KillError, LoadAvg,
    MemoryDetails, MemoryModule, MemoryPressure, MemoryRefreshKind, Motherboard, NumaNode, Pid,
    Pressure, Process, ProcessCapabilities, ProcessIo, ProcessLimit, ProcessLimits,
    ProcessNamespace, ProcessNetwork, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate,
    Product, RefreshKind, Signal, System, ThreadKind, UpdateKind, VirtualizationInfo, ZramDevice,
    get_current_pid,
};
#[cfg(feature = "user")]
pub use crate::user::{Group, Groups, User, Users};

pub use crate::support::error::Error;
