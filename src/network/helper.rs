use std::collections::HashMap;
use std::ffi::OsString;

use crate::NetworkData;
#[cfg(not(windows))]
use crate::platform::unix::network as network_helper;
#[cfg(windows)]
use crate::platform::windows::ffi::network as network_helper;

/// Interface addresses are OS-independent
pub(crate) fn refresh_networks_addresses(interfaces: &mut HashMap<OsString, NetworkData>) {
    #[cfg(windows)]
    {
        // One GetAdaptersAddresses pass yields both IP networks and MACs.
        match network_helper::get_interface_address_data() {
            Ok(interface_data) => {
                for data in interface_data {
                    if let Some(interface) = interfaces.get_mut(&data.name) {
                        interface.inner.ip_networks =
                            data.ip_networks.into_iter().collect::<Vec<_>>();
                        interface.inner.mac_addr = data.mac_addr;
                    }
                }
            }
            Err(_e) => {
                sinf_debug!("refresh_networks_addresses failed: {:?}", _e);
            }
        }
    }
    #[cfg(not(windows))]
    {
        network_helper::refresh_network_interfaces(interfaces);
    }
}
