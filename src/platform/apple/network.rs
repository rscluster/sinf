use std::collections::HashMap;
use std::ffi::OsString;

#[cfg(target_os = "macos")]
use crate::network::Neighbor;
use crate::network::refresh_networks_addresses;
use crate::{Error, NetworkData};

#[cfg(target_os = "macos")]
pub(crate) fn neighbors() -> Vec<Neighbor> {
    crate::sys::inner::network::neighbors()
}

pub(crate) struct NetworksInner {
    pub(crate) interfaces: HashMap<OsString, NetworkData>,
}

impl NetworksInner {
    pub(crate) fn new() -> Result<Self, Error> {
        if cfg!(target_os = "macos") {
            Ok(Self {
                interfaces: HashMap::new(),
            })
        } else {
            Err(Error::Unsupported)
        }
    }

    pub(crate) fn list(&self) -> &HashMap<OsString, NetworkData> {
        &self.interfaces
    }

    pub(crate) fn refresh(&mut self, remove_not_listed_interfaces: bool) {
        #[cfg(target_os = "macos")]
        crate::sys::inner::network::update_networks(&mut self.interfaces);
        if remove_not_listed_interfaces {
            self.interfaces.retain(|_, interface| {
                if !interface.inner.updated {
                    return false;
                }
                interface.inner.updated = false;
                true
            });
        } else {
            for interface in self.interfaces.values_mut() {
                interface.inner.updated = false;
            }
        }
        refresh_networks_addresses(&mut self.interfaces);
    }
}
