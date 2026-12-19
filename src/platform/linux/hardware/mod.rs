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
use crate::hardware::Hardware;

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
