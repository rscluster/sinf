mod battery;
mod display;
mod dmi;
mod helpers;
mod network;
mod pci;
mod sensor;
mod storage;
mod usb;

use crate::Error;
use crate::hardware::{Hardware, HardwareRefreshKind};

#[cfg(all(feature = "fuzzing", target_os = "linux"))]
pub(crate) fn fuzz_dmi(data: &[u8]) -> usize {
    dmi::fuzz_parse_memory(data)
}

#[cfg(all(feature = "fuzzing", target_os = "linux"))]
pub(crate) fn fuzz_edid(data: &[u8]) -> bool {
    display::fuzz_parse_edid(data)
}

#[cfg(feature = "multithread")]
fn pair<T, U>(first: impl FnOnce() -> T + Send, second: impl FnOnce() -> U + Send) -> (T, U)
where
    T: Send,
    U: Send,
{
    rayon::join(first, second)
}

#[cfg(not(feature = "multithread"))]
fn pair<T, U>(first: impl FnOnce() -> T, second: impl FnOnce() -> U) -> (T, U) {
    (first(), second())
}

fn sections() -> Hardware {
    let (
        ((bios, board), (chassis, memory_devices)),
        ((network_devices, pci_devices), (usb_devices, (batteries, power_supplies))),
    ) = pair(
        || {
            pair(
                || pair(dmi::bios, dmi::board),
                || pair(dmi::chassis, dmi::memory_devices),
            )
        },
        || {
            pair(
                || pair(network::load, pci::load),
                || pair(usb::load, battery::load),
            )
        },
    );
    let ((sensors, displays), storage_devices) =
        pair(|| pair(sensor::load, display::load), storage::load);
    Hardware {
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
    }
}

pub(crate) fn load() -> Result<Hardware, Error> {
    Ok(sections())
}

pub(crate) fn load_specifics(kind: HardwareRefreshKind) -> Result<Hardware, Error> {
    if kind == HardwareRefreshKind::everything() {
        return load();
    }
    let (bios, board, chassis) = if kind.firmware() {
        let ((bios, board), chassis) = pair(|| pair(dmi::bios, dmi::board), dmi::chassis);
        (bios, board, chassis)
    } else {
        (None, None, None)
    };
    let memory_devices = if kind.memory_devices() {
        dmi::memory_devices()
    } else {
        Vec::new()
    };
    let network_devices = if kind.network_devices() {
        network::load()
    } else {
        Vec::new()
    };
    let pci_devices = if kind.pci_devices() {
        pci::load()
    } else {
        Vec::new()
    };
    let usb_devices = if kind.usb_devices() {
        usb::load()
    } else {
        Vec::new()
    };
    let (batteries, power_supplies) = if kind.power_supplies() {
        battery::load()
    } else {
        (Vec::new(), Vec::new())
    };
    let sensors = if kind.sensors() {
        sensor::load()
    } else {
        Vec::new()
    };
    let displays = if kind.displays() {
        display::load()
    } else {
        Vec::new()
    };
    let storage_devices = if kind.storage_devices() {
        storage::load()
    } else {
        Vec::new()
    };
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
