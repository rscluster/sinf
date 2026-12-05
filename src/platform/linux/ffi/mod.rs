#[cfg(feature = "system")]
mod concurrency;
#[cfg(feature = "disk")]
mod disk;
#[cfg(feature = "gpu")]
pub(crate) mod gpu;
#[cfg(any(feature = "network", feature = "system"))]
pub(crate) mod netlink;
#[cfg(feature = "system")]
pub(crate) mod process;
#[cfg(feature = "disk")]
pub(crate) mod smart;
#[cfg(feature = "system")]
mod system;
#[cfg(feature = "network")]
pub(crate) mod wireless;

#[cfg(feature = "system")]
pub(crate) use self::concurrency::SharedMut;
#[cfg(feature = "disk")]
pub(super) use self::disk::{statvfs_inodes, statvfs_values};
#[cfg(all(feature = "system", target_os = "android"))]
pub(super) use self::system::system_property;
#[cfg(feature = "system")]
pub(super) use self::system::{
    boot_time_clock, clock_ticks, hostname, open_files_limit, page_size, sysinfo_uptime, uname,
};
