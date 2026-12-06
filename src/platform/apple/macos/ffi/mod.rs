// IOKit is available on macOS and, until very recent versions, on iOS.
cfg_select! {
    feature = "disk" => {
        mod disk;
        pub(crate) use self::disk::*;
    }
    _ => {}
}

#[cfg(all(not(feature = "apple-sandbox"), feature = "system"))]
mod cpu;
#[cfg(all(not(feature = "apple-sandbox"), feature = "system"))]
pub(crate) use self::cpu::pmgr_voltage_states;

#[cfg(all(
    not(feature = "apple-sandbox"),
    feature = "component",
    any(target_arch = "x86", target_arch = "x86_64"),
))]
mod smc;
#[cfg(all(
    not(feature = "apple-sandbox"),
    feature = "component",
    any(target_arch = "x86", target_arch = "x86_64"),
))]
pub(crate) use self::smc::{SmcConnection, SmcKey};

#[cfg(all(
    feature = "component",
    not(feature = "apple-sandbox"),
    target_arch = "aarch64",
))]
mod hid;
#[cfg(all(
    feature = "component",
    not(feature = "apple-sandbox"),
    target_arch = "aarch64",
))]
pub(crate) use self::hid::{HidServiceClient, HidTemperatureClient};

#[cfg(all(feature = "system", not(feature = "apple-sandbox")))]
mod system;
#[cfg(all(feature = "system", not(feature = "apple-sandbox")))]
pub(crate) use self::system::{io_platform_property, platform_serial_number, platform_uuid};
