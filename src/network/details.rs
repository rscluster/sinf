use std::net::IpAddr;

use super::{NetworkData, Networks};

/// A network route.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Destination network.
    pub destination: IpAddr,
    /// Gateway address.
    pub gateway: IpAddr,
    /// Output interface.
    pub interface: String,
    /// Route metric.
    pub metric: Option<u32>,
    /// Destination prefix length.
    pub prefix_length: Option<u8>,
    /// Kernel route flags.
    pub flags: u32,
}

/// A network socket connection.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// Protocol, for example `tcp` or `udp6`.
    pub protocol: String,
    /// Local address in `ip:port` form.
    pub local_address: String,
    /// Remote address in `ip:port` form.
    pub remote_address: String,
    /// Connection state.
    pub state: String,
    /// Socket inode.
    pub inode: u64,
    /// Owning user ID.
    pub uid: Option<u32>,
}

/// Wireless information for an interface.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WirelessInfo {
    /// Service set identifier.
    pub ssid: Option<String>,
    /// Signal level in dBm.
    pub signal_dbm: Option<i32>,
    /// Link quality.
    pub link_quality: Option<u8>,
    /// Frequency in MHz.
    pub frequency_mhz: Option<u32>,
}

impl Networks {
    /// Returns the system routes.
    ///
    /// Available on Linux, Android and Windows.
    pub fn routes(&self) -> Vec<Route> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                crate::sys::network::routes()
            }
            _ => Vec::new(),
        }
    }

    /// Returns the DNS servers configured on the system.
    ///
    /// Available on Linux, Android and Windows.
    pub fn dns_servers(&self) -> Vec<IpAddr> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                crate::sys::network::dns_servers()
            }
            _ => Vec::new(),
        }
    }

    /// Returns the open socket connections.
    ///
    /// Available on Linux, Android and Windows. Windows does not expose socket
    /// inodes or numeric user IDs here, so `inode` is `0` and `uid` is `None`.
    pub fn connections(&self) -> Vec<Connection> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => {
                crate::sys::network::connections()
            }
            _ => Vec::new(),
        }
    }
}

impl NetworkData {
    /// Returns wireless information for this interface, when it is a wireless device.
    ///
    /// Available on Linux, Android and Windows.
    pub fn wireless(&self) -> Option<WirelessInfo> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", windows) => self.inner.wireless(),
            _ => None,
        }
    }
}
