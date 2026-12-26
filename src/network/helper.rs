use std::collections::HashMap;
use std::ffi::OsString;

use crate::NetworkData;
#[cfg(not(windows))]
use crate::platform::unix::network as network_helper;
#[cfg(windows)]
use crate::platform::windows::ffi::network as network_helper;

/// Interface addresses are OS-independent.
#[cfg(not(windows))]
pub(crate) fn refresh_networks_addresses(interfaces: &mut HashMap<OsString, NetworkData>) {
    network_helper::refresh_network_interfaces(interfaces);
}

/// Windows variant: MAC addresses come from the `GetIfTable2` rows the caller
/// already read and unicast IP networks from one `GetUnicastIpAddressTable`
/// call. This avoids `GetAdaptersAddresses`, whose one-time cold-start cost
/// is roughly 15 ms on a fresh process.
#[cfg(windows)]
pub(crate) fn refresh_networks_addresses(
    interfaces: &mut HashMap<OsString, NetworkData>,
    rows: &[network_helper::InterfaceRow],
) {
    let mut networks = network_helper::get_unicast_networks();
    for row in rows {
        if let Some(interface) = interfaces.get_mut(&row.name) {
            interface.inner.mac_addr = row.mac_addr;
            match networks.remove(&row.interface_index) {
                Some(ip_networks) => {
                    interface.inner.ip_networks = ip_networks.into_iter().collect::<Vec<_>>();
                }
                None => interface.inner.ip_networks.clear(),
            }
        }
    }
}
