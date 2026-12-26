mod battery;
mod device;
mod display;
mod pci;
mod smbios;
mod usb;

#[cfg(feature = "network")]
mod network;
#[cfg(feature = "component")]
mod sensors;
#[cfg(feature = "disk")]
mod storage;

use crate::Error;
use crate::hardware::{Hardware, HardwareRefreshKind};

#[cfg(feature = "network")]
fn network_devices() -> Vec<crate::hardware::NetworkDevice> {
    network::load()
}

#[cfg(not(feature = "network"))]
fn network_devices() -> Vec<crate::hardware::NetworkDevice> {
    Vec::new()
}

#[cfg(feature = "component")]
fn sensors() -> Vec<crate::hardware::Sensor> {
    sensors::load()
}

#[cfg(not(feature = "component"))]
fn sensors() -> Vec<crate::hardware::Sensor> {
    Vec::new()
}

#[cfg(feature = "disk")]
fn storage_devices() -> Vec<crate::hardware::StorageDevice> {
    storage::load()
}

#[cfg(not(feature = "disk"))]
fn storage_devices() -> Vec<crate::hardware::StorageDevice> {
    Vec::new()
}

pub(crate) fn load_specifics(_kind: HardwareRefreshKind) -> Result<Hardware, Error> {
    load()
}

pub(crate) fn load() -> Result<Hardware, Error> {
    let table = crate::sys::ffi::get_smbios_table();
    let (bios, board, chassis, memory_devices) = smbios::load(table.as_deref());
    // PCI and USB both need the present-device list. Walk SetupAPI once and
    // share the result instead of enumerating every device twice.
    let devices = device::present_devices();

    let ((network_devices, pci_devices), (usb_devices, (batteries, power_supplies))) =
        crate::sys::parallel::join(
            || crate::sys::parallel::join(network_devices, || pci::load(&devices)),
            || crate::sys::parallel::join(|| usb::load(&devices), battery::load),
        );
    let ((sensors, displays), storage_devices) = crate::sys::parallel::join(
        || crate::sys::parallel::join(sensors, display::load),
        storage_devices,
    );

    Ok(Hardware {
        bios,
        board,
        chassis,
        memory_devices,
        network_devices,
        pci_devices,
        usb_devices,
        batteries,
        power_supplies,
        sensors,
        displays,
        storage_devices,
    })
}
