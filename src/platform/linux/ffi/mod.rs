#[cfg(feature = "disk")]
mod disk;
#[cfg(feature = "system")]
mod system;

#[cfg(feature = "disk")]
pub(super) use self::disk::{statvfs_inodes, statvfs_values};
#[cfg(all(feature = "system", target_os = "android"))]
pub(super) use self::system::system_property;
#[cfg(feature = "system")]
pub(super) use self::system::{
    boot_time_clock, clock_ticks, hostname, open_files_limit, page_size, sysinfo_uptime, uname,
};
