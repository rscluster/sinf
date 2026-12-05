use std::collections::HashMap;
use std::ffi::OsString;

use super::utils;
use crate::network::refresh_networks_addresses;
use crate::platform::bsd::network::remove_stale;
use crate::platform::network_data::{NetworkDataInner, NetworkSnapshot};
use crate::sys::ffi::network::{interface_count, interface_info};
use crate::{Error, InterfaceOperationalState, NetworkData};

pub(crate) struct NetworksInner {
    pub(crate) interfaces: HashMap<OsString, NetworkData>,
}

impl NetworksInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            interfaces: HashMap::new(),
        })
    }

    pub(crate) fn list(&self) -> &HashMap<OsString, NetworkData> {
        &self.interfaces
    }

    pub(crate) fn refresh(&mut self, remove_not_listed_interfaces: bool) {
        refresh_interfaces(&mut self.interfaces);
        remove_stale(&mut self.interfaces, remove_not_listed_interfaces);
        refresh_networks_addresses(&mut self.interfaces);
    }
}

fn refresh_interfaces(interfaces: &mut HashMap<OsString, NetworkData>) {
    let Some(nb_interfaces) = interface_count() else {
        return;
    };

    for interface in interfaces.values_mut() {
        interface.inner.updated = false;
    }

    for row in 1..=nb_interfaces {
        let Some(data) = interface_info(row) else {
            continue;
        };
        let name = utils::c_buf_to_os_string(&data.name);
        if name.is_empty() {
            continue;
        }
        let mtu = data.mtu as u64;
        let baudrate = data.baudrate;
        let link_speed = (baudrate != 0).then_some(baudrate);
        let operational_state =
            InterfaceOperationalState::from_flag(data.flags, data.link_state.into());
        let snapshot = NetworkSnapshot::new(
            data.ibytes,
            data.obytes,
            data.ipackets,
            data.opackets,
            data.ierrors,
            data.oerrors,
        );

        match interfaces.entry(name) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.get_mut().inner.update(
                    snapshot,
                    mtu,
                    link_speed,
                    link_speed,
                    operational_state,
                );
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(NetworkData {
                    inner: NetworkDataInner::new_with_zero_history(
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
