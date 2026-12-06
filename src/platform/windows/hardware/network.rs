use std::collections::HashSet;

use crate::hardware::{NetworkBusType, NetworkDevice};
use crate::sys::ffi::wireless::wireless_interface_guids;
use crate::sys::network::hardware_interfaces;

pub(super) fn load() -> Vec<NetworkDevice> {
    let wireless: HashSet<_> = wireless_interface_guids().into_iter().collect();

    hardware_interfaces()
        .into_iter()
        .map(|(name, guid)| NetworkDevice {
            name: name.to_string_lossy().into_owned(),
            driver: None,
            pci_address: None,
            virtual_device: false,
            bus_type: NetworkBusType::Other,
            usb: None,
            is_wireless: wireless.contains(&guid),
        })
        .collect()
}
