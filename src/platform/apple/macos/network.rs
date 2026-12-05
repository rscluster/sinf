use std::collections::{HashMap, hash_map};

use libc::{IFF_RUNNING, IFF_UP};

use crate::platform::network_data::{NetworkDataInner, NetworkSnapshot};
use crate::sys::ffi::network::{self, NetCounters};
use crate::{InterfaceOperationalState, NetworkData};

pub(crate) fn update_networks(interfaces: &mut HashMap<std::ffi::OsString, NetworkData>) {
    let Some(raw_interfaces) = network::interfaces() else {
        return;
    };

    for raw_interface in raw_interfaces {
        let Some(name) = network::interface_name(raw_interface.index) else {
            continue;
        };

        let mtu = raw_interface.mtu;
        let link_speed = (raw_interface.baudrate != 0).then_some(raw_interface.baudrate);
        let operational_state = InterfaceOperationalState::from_flags(raw_interface.flags);

        let counters = network::interface_counters(raw_interface.index);

        match interfaces.entry(name) {
            hash_map::Entry::Occupied(mut entry) => {
                let interface = &mut entry.get_mut().inner;
                if let Some(counters) = counters {
                    interface.update(
                        snapshot(counters),
                        mtu,
                        link_speed,
                        link_speed,
                        operational_state,
                    );
                } else {
                    sinf_debug!("Cannot get network interface data usage: sysctl failed");
                    interface.update_metadata(mtu, link_speed, link_speed, operational_state);
                }
            }
            hash_map::Entry::Vacant(entry) => {
                let snapshot = if let Some(counters) = counters {
                    snapshot(counters)
                } else {
                    sinf_debug!("Cannot get network interface data usage: sysctl failed");
                    NetworkSnapshot::default()
                };
                entry.insert(NetworkData {
                    inner: NetworkDataInner::new(
                        snapshot,
                        mtu,
                        link_speed,
                        link_speed,
                        operational_state,
                    ),
                });
            }
        }
    }
}

fn snapshot(counters: NetCounters) -> NetworkSnapshot {
    NetworkSnapshot::new(
        counters.ibytes,
        counters.obytes,
        counters.ipackets,
        counters.opackets,
        counters.ierrors,
        counters.oerrors,
    )
}

impl InterfaceOperationalState {
    fn from_flags(flags: core::ffi::c_int) -> Self {
        // Based on the BSD version in `src/platform/bsd/network/mod.rs`.
        if (flags & IFF_RUNNING) != 0 {
            if (flags & IFF_UP) != 0 {
                Self::Up
            } else {
                Self::Dormant
            }
        } else {
            Self::Down
        }
    }
}
