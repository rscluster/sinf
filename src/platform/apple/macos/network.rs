use std::collections::{HashMap, hash_map};

use libc::{IFF_RUNNING, IFF_UP};

use crate::network::{MacAddr, Neighbor, NeighborState};
use crate::platform::network_data::{LinkDetails, NetworkDataInner, NetworkSnapshot};
use crate::sys::ffi::network::{self, NetCounters};
use crate::{InterfaceOperationalState, NetworkData};

fn link_details(raw_interface: &network::RouteInterface, counters: NetCounters) -> LinkDetails {
    LinkDetails {
        duplex: None,
        carrier: Some((raw_interface.flags & IFF_RUNNING) != 0),
        carrier_changes: None,
        rx_dropped: counters.iqdrops,
        tx_dropped: counters.snd_drops,
        rx_multicast: counters.imcasts,
        tx_multicast: counters.omcasts,
        collisions: counters.collisions,
        rx_fifo_errors: 0,
        tx_fifo_errors: 0,
    }
}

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
        let details = counters.map(|counters| link_details(&raw_interface, counters));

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
                if let Some(details) = details {
                    interface.set_link_details(details);
                }
            }
            hash_map::Entry::Vacant(entry) => {
                let snapshot = if let Some(counters) = counters {
                    snapshot(counters)
                } else {
                    sinf_debug!("Cannot get network interface data usage: sysctl failed");
                    NetworkSnapshot::default()
                };
                let mut data = NetworkData {
                    inner: NetworkDataInner::new(
                        snapshot,
                        mtu,
                        link_speed,
                        link_speed,
                        operational_state,
                    ),
                };
                if let Some(details) = details {
                    data.inner.set_link_details(details);
                }
                entry.insert(data);
            }
        }
    }
}

pub(crate) fn neighbors() -> Vec<Neighbor> {
    network::raw_neighbors()
        .into_iter()
        .map(|raw| {
            let interface = raw
                .interface_index
                .and_then(|index| network::interface_name(index as libc::c_int))
                .and_then(|name| name.into_string().ok());
            let mac_address = raw.mac_address.map(MacAddr);
            let state = if mac_address.is_some() {
                NeighborState::Reachable
            } else {
                NeighborState::Incomplete
            };
            Neighbor {
                ip: raw.ip,
                mac_address,
                interface,
                state,
                is_router: (raw.flags & libc::RTF_ROUTER) != 0,
            }
        })
        .collect()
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
