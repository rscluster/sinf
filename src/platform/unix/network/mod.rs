mod address;

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

use crate::IpNetwork;
use crate::platform::unix::ffi::network::InterfaceAddress;

pub(crate) use self::address::ip_mask_to_prefix;

pub(crate) fn refresh_network_interfaces(interfaces: &mut HashMap<OsString, crate::NetworkData>) {
    let Some(interface_iter) = InterfaceAddress::new() else {
        return;
    };
    let mut ifaces: HashMap<OsString, HashSet<IpNetwork>> = HashMap::new();

    for entry in interface_iter.iter() {
        let Some(name) = entry.name() else {
            continue;
        };
        let bytes = name.to_bytes();
        // Interface names may carry the form `<interface name>:<sub-interface index>`.
        let bytes = if let Some(pos) = bytes.iter().rposition(|b| *b == b':') {
            &bytes[..pos]
        } else {
            bytes
        };
        if bytes.is_empty() {
            continue;
        }
        let interface_name = OsString::from_vec(bytes.to_vec());

        // Do work only when the existing interfaces contain this one.
        let Some(interface) = interfaces.get_mut(&interface_name) else {
            continue;
        };

        if let Some(mac_addr) = entry.mac_addr() {
            interface.inner.mac_addr = mac_addr;
        }
        if let Some(ip) = entry.ip() {
            let prefix = entry
                .netmask()
                .and_then(|netmask| ip_mask_to_prefix(netmask).ok())
                .unwrap_or(0);
            ifaces
                .entry(interface_name)
                .and_modify(|values| {
                    values.insert(IpNetwork { addr: ip, prefix });
                })
                .or_insert(HashSet::from([IpNetwork { addr: ip, prefix }]));
        }
    }

    for (interface_name, ip_networks) in ifaces {
        if let Some(interface) = interfaces.get_mut(&interface_name) {
            interface.inner.ip_networks = ip_networks.into_iter().collect::<Vec<_>>();
        }
    }
}
