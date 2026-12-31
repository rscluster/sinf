use std::fmt;
use std::net::IpAddr;

use super::{MacAddr, NetworkData, Networks};

/// The kernel state of a neighbour (ARP/NDP) entry.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeighborState {
    /// Address resolution is in progress.
    Incomplete,
    /// The neighbour is reachable.
    Reachable,
    /// The neighbour cache entry is stale.
    Stale,
    /// Verification is delayed.
    Delay,
    /// The neighbour is being probed.
    Probe,
    /// Address resolution failed.
    Failed,
    /// The interface does not use ARP.
    NoArp,
    /// The neighbour entry is permanent.
    Permanent,
    /// Any other kernel-specific state value.
    Other(u16),
}

impl NeighborState {
    /// Converts a Linux `NUD_*` state value into a [`NeighborState`].
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub(crate) fn from_raw(value: u16) -> Self {
        match value {
            0x01 => Self::Incomplete,
            0x02 => Self::Reachable,
            0x04 => Self::Stale,
            0x08 => Self::Delay,
            0x10 => Self::Probe,
            0x20 => Self::Failed,
            0x40 => Self::NoArp,
            0x80 => Self::Permanent,
            other => Self::Other(other),
        }
    }
}

impl fmt::Display for NeighborState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incomplete => f.write_str("incomplete"),
            Self::Reachable => f.write_str("reachable"),
            Self::Stale => f.write_str("stale"),
            Self::Delay => f.write_str("delay"),
            Self::Probe => f.write_str("probe"),
            Self::Failed => f.write_str("failed"),
            Self::NoArp => f.write_str("no_arp"),
            Self::Permanent => f.write_str("permanent"),
            Self::Other(value) => write!(f, "0x{value:02x}"),
        }
    }
}

/// A neighbour (ARP/NDP) entry in the kernel neighbour table.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbor {
    /// Neighbour IP address.
    pub ip: IpAddr,
    /// Link-layer address, when known.
    pub mac_address: Option<MacAddr>,
    /// Interface associated with the entry, when known.
    pub interface: Option<String>,
    /// Kernel neighbour state.
    pub state: NeighborState,
    /// Whether the neighbour is flagged as a router (`NTF_ROUTER`).
    pub is_router: bool,
}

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

    /// Returns the system routes cached until the next refresh on Windows;
    /// other platforms behave like [`Networks::routes`].
    pub fn routes_cached(&self) -> Vec<Route> {
        cfg_select! {
            windows => {
                self.inner.routes_cached()
            }
            _ => {
                self.routes()
            }
        }
    }

    /// Returns the configured DNS servers cached until the next refresh on
    /// Windows; other platforms behave like [`Networks::dns_servers`].
    pub fn dns_servers_cached(&self) -> Vec<IpAddr> {
        cfg_select! {
            windows => {
                self.inner.dns_servers_cached()
            }
            _ => {
                self.dns_servers()
            }
        }
    }

    /// Returns the kernel neighbour (ARP/NDP) table.
    ///
    /// Available on Linux, Android, Windows and macOS. Linux and Android use
    /// netlink `RTM_GETNEIGH` with a `/proc/net/arp` fallback for IPv4; Windows
    /// queries the IPv4 and IPv6 neighbour tables through `GetIpNetTable2`;
    /// macOS reads the routing table through `NET_RT_FLAGS`/`RTF_LLINFO` (the
    /// kernel does not expose Linux-style neighbour states, so resolved entries
    /// map to `Reachable` and entries without a link-layer address to
    /// `Incomplete`). Other platforms return an empty vector.
    pub fn neighbors(&self) -> Vec<Neighbor> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", target_os = "macos", windows) => {
                crate::sys::network::neighbors()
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
