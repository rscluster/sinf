mod addresses;
mod details;
mod neighbors;
mod nl80211;
mod state;
mod sysfs;
mod wireless;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;

use crate::network::refresh_networks_addresses;
use crate::{Error, NetworkData};

pub(crate) use self::details::{connections, dns_servers, routes};
pub(crate) use self::neighbors::neighbors;
use self::sysfs::refresh_networks_list_from_sysfs;
pub(crate) use self::wireless::refresh_wireless;
pub(crate) use crate::platform::network_data::NetworkDataInner;

pub(crate) struct NetworksInner {
    pub(crate) interfaces: HashMap<OsString, NetworkData>,
}

impl NetworksInner {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self {
            interfaces: HashMap::new(),
        })
    }

    pub(crate) fn new_with_addresses() -> Result<Self, Error> {
        Ok(Self {
            interfaces: addresses::load(),
        })
    }

    pub(crate) fn list(&self) -> &HashMap<OsString, NetworkData> {
        &self.interfaces
    }

    pub(crate) fn refresh(&mut self, remove_not_listed_interfaces: bool) {
        refresh_networks_list_from_sysfs(
            &mut self.interfaces,
            remove_not_listed_interfaces,
            Path::new("/sys/class/net/"),
        );
        refresh_networks_addresses(&mut self.interfaces);
        refresh_wireless(&mut self.interfaces);
    }
}
