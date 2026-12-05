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
        let interface_networks = network_helper::get_interface_ip_networks();
        for (interface_name, ip_networks) in interface_networks {
            if let Some(interface) = interfaces.get_mut(&interface_name) {
                interface.inner.ip_networks = ip_networks.into_iter().collect::<Vec<_>>();
            }
        }
        match network_helper::get_interface_address() {
            Ok(ifa_iterator) => {
                for (name, ifa) in ifa_iterator {
                    if let Some(interface) = interfaces.get_mut(&name) {
                        interface.inner.mac_addr = ifa;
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
