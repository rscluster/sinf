use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

use crate::platform::network_data::{NetworkDataInner, NetworkSnapshot};
use crate::platform::unix::ffi::network::InterfaceAddress;
use crate::platform::unix::network::ip_mask_to_prefix;
use crate::{InterfaceOperationalState, IpNetwork, MacAddr, NetworkData};

pub(super) fn load() -> HashMap<OsString, NetworkData> {
    let Some(addresses) = InterfaceAddress::new() else {
        return HashMap::new();
    };
    let mut interfaces: HashMap<OsString, (Option<MacAddr>, HashSet<IpNetwork>)> = HashMap::new();
    for entry in addresses.iter() {
        let Some(name) = entry.name() else {
            continue;
        };
        let bytes = name.to_bytes();
        let bytes = match bytes.iter().rposition(|byte| *byte == b':') {
            Some(position) => &bytes[..position],
            None => bytes,
        };
        if bytes.is_empty() {
            continue;
        }
        let name = OsString::from_vec(bytes.to_vec());
        let state = interfaces.entry(name).or_default();
        if let Some(mac) = entry.mac_addr() {
            state.0 = Some(mac);
        }
        if let Some(ip) = entry.ip() {
            let prefix = entry
                .netmask()
                .and_then(|mask| ip_mask_to_prefix(mask).ok())
                .unwrap_or(0);
            state.1.insert(IpNetwork { addr: ip, prefix });
        }
    }
    interfaces
        .into_iter()
        .map(|(name, (mac, networks))| {
            let mut inner = NetworkDataInner::new(
                NetworkSnapshot::default(),
                0,
                None,
                None,
                InterfaceOperationalState::Unknown,
            );
            if let Some(mac) = mac {
                inner.mac_addr = mac;
            }
            inner.ip_networks = networks.into_iter().collect();
            (name, NetworkData { inner })
        })
        .collect()
}
