#[cfg(any(
    feature = "component",
    feature = "disk",
    feature = "gpu",
    feature = "hardware",
    feature = "network",
    feature = "system",
    feature = "user"
))]
pub(crate) mod ffi;

#[cfg(any(
    feature = "disk",
    feature = "hardware",
    feature = "network",
    feature = "system"
))]
mod parallel;

cfg_select! {
    feature = "system" => {
        pub(crate) mod cpu;
        mod motherboard;
        mod process;
        mod product;
        mod smbios;
        pub(crate) mod system;

        pub(crate) use self::cpu::CpuInner;
        pub(crate) use self::ffi::handles::open_files_for_pids as open_files_lists;
        pub(crate) use self::motherboard::MotherboardInner;
        pub(crate) use self::process::ProcessInner;
        pub(crate) use self::product::ProductInner;
        pub(crate) use self::system::SystemInner;
        pub use self::system::{MINIMUM_CPU_UPDATE_INTERVAL, SUPPORTED_SIGNALS};
    }
    _ => {}
}
cfg_select! {
    feature = "disk" => {
        pub(crate) mod disk;

        pub(crate) use self::disk::{DiskInner, DisksInner};
    }
    _ => {}
}
cfg_select! {
    feature = "component" => {
        pub mod component;

        pub(crate) use self::component::{ComponentInner, ComponentsInner};
    }
    _ => {}
}
cfg_select! {
    feature = "gpu" => {
        mod gpu;

        pub(crate) use self::gpu::{GpuInner, GpusInner};
    }
    _ => {}
}
cfg_select! {
    feature = "network" => {
        pub(crate) mod network;

        pub(crate) use self::network::{NetworkDataInner, NetworksInner};
    }
    _ => {}
}
cfg_select! {
    feature = "user" => {
        mod groups;
        mod users;

        pub(crate) use self::groups::{get_groups, new_groups};
        pub(crate) use self::users::{get_users, new_users};
        pub(crate) use self::users::UserInner;
    }
    _ => {}
}
cfg_select! {
    any(feature = "user", feature = "system") => {
        mod sid;

        pub use self::sid::Sid;
    }
    _ => {}
}

// Present so rustfmt can format these modules.
#[cfg(any())]
mod component;
#[cfg(any())]
mod cpu;
#[cfg(any())]
mod disk;
#[cfg(any())]
mod gpu;
#[cfg(any())]
mod groups;
#[cfg(any())]
mod motherboard;
#[cfg(any())]
mod network;
#[cfg(any())]
mod process;
#[cfg(any())]
mod product;
#[cfg(any())]
mod sid;
#[cfg(any())]
mod smbios;
#[cfg(any())]
mod system;
#[cfg(any())]
mod users;

#[cfg(feature = "hardware")]
pub(crate) mod hardware;

#[cfg(all(feature = "hardware", not(feature = "system")))]
mod smbios;
