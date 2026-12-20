//! Windows route and socket-table FFI.

use std::ffi::c_void;
use std::mem::size_of;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr::{NonNull, null_mut};

use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetExtendedTcpTable, GetExtendedUdpTable, GetIpForwardTable2, GetIpNetTable2,
    MIB_IPFORWARD_ROW2, MIB_IPFORWARD_TABLE2, MIB_IPNET_ROW2, MIB_IPNET_TABLE2,
    MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID,
    TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows::Win32::NetworkManagement::Ndis::NET_LUID_LH;
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, NL_NEIGHBOR_STATE, NlnsDelay, NlnsIncomplete, NlnsMaximum, NlnsPermanent,
    NlnsProbe, NlnsReachable, NlnsStale, NlnsUnreachable, SOCKADDR, SOCKADDR_INET,
};

use crate::sys::ffi::network::get_ip_address_from_socket_address;
use crate::{Connection, MacAddr, Neighbor, NeighborState, Route};

pub(crate) fn routes_v4() -> Vec<Route> {
    routes_for_family(AF_INET)
}

pub(crate) fn routes_v6() -> Vec<Route> {
    routes_for_family(AF_INET6)
}

fn routes_for_family(family: windows::Win32::Networking::WinSock::ADDRESS_FAMILY) -> Vec<Route> {
    let mut table: *mut MIB_IPFORWARD_TABLE2 = null_mut();
    if unsafe { GetIpForwardTable2(family, &mut table) } != ERROR_SUCCESS || table.is_null() {
        return Vec::new();
    }

    let mut routes = Vec::new();
    unsafe {
        let entries = (*table).Table.as_ptr();
        for index in 0..(*table).NumEntries {
            let row: &MIB_IPFORWARD_ROW2 = &*entries.add(index as usize);
            let (Some(destination), Some(gateway)) = (
                ip_from_inet(&row.DestinationPrefix.Prefix),
                ip_from_inet(&row.NextHop),
            ) else {
                continue;
            };
            routes.push(Route {
                destination,
                gateway,
                interface: interface_alias(row),
                metric: Some(row.Metric),
                prefix_length: Some(row.DestinationPrefix.PrefixLength),
                flags: 0,
            });
        }
        FreeMibTable(table as _);
    }
    routes
}

fn ip_from_inet(address: &SOCKADDR_INET) -> Option<IpAddr> {
    let address = NonNull::new(address as *const SOCKADDR_INET as *mut SOCKADDR)?;
    get_ip_address_from_socket_address(address)
}

fn interface_alias(row: &MIB_IPFORWARD_ROW2) -> String {
    interface_alias_luid(&row.InterfaceLuid)
}

fn interface_alias_luid(luid: &NET_LUID_LH) -> String {
    let mut buffer = [0u16; 256];
    if unsafe {
        windows::Win32::NetworkManagement::IpHelper::ConvertInterfaceLuidToAlias(luid, &mut buffer)
    } != ERROR_SUCCESS
    {
        return String::new();
    }
    let len = buffer.iter().position(|&value| value == 0).unwrap_or(0);
    String::from_utf16_lossy(&buffer[..len])
}

pub(crate) fn neighbors_v4() -> Vec<Neighbor> {
    neighbors_for_family(AF_INET)
}

pub(crate) fn neighbors_v6() -> Vec<Neighbor> {
    neighbors_for_family(AF_INET6)
}

fn neighbors_for_family(
    family: windows::Win32::Networking::WinSock::ADDRESS_FAMILY,
) -> Vec<Neighbor> {
    let mut table: *mut MIB_IPNET_TABLE2 = null_mut();
    if unsafe { GetIpNetTable2(family, &mut table) } != ERROR_SUCCESS || table.is_null() {
        return Vec::new();
    }

    let mut neighbors = Vec::new();
    unsafe {
        let entries = (*table).Table.as_ptr();
        for index in 0..(*table).NumEntries {
            let row: &MIB_IPNET_ROW2 = &*entries.add(index as usize);
            let Some(ip) = ip_from_inet(&row.Address) else {
                continue;
            };
            let Some(state) = neighbor_state(row.State) else {
                continue;
            };
            let interface = interface_alias_luid(&row.InterfaceLuid);
            neighbors.push(Neighbor {
                ip,
                mac_address: neighbor_mac(&row.PhysicalAddress, row.PhysicalAddressLength),
                interface: (!interface.is_empty()).then_some(interface),
                state,
                is_router: (row.Anonymous.Flags & 0x01) != 0,
            });
        }
        FreeMibTable(table as _);
    }
    neighbors
}

fn neighbor_state(state: NL_NEIGHBOR_STATE) -> Option<NeighborState> {
    if state == NlnsUnreachable {
        Some(NeighborState::Failed)
    } else if state == NlnsIncomplete {
        Some(NeighborState::Incomplete)
    } else if state == NlnsProbe {
        Some(NeighborState::Probe)
    } else if state == NlnsDelay {
        Some(NeighborState::Delay)
    } else if state == NlnsStale {
        Some(NeighborState::Stale)
    } else if state == NlnsReachable {
        Some(NeighborState::Reachable)
    } else if state == NlnsPermanent {
        Some(NeighborState::Permanent)
    } else if state == NlnsMaximum {
        None
    } else {
        Some(NeighborState::Other(
            u16::try_from(state.0).unwrap_or(u16::MAX),
        ))
    }
}

fn neighbor_mac(address: &[u8; 32], length: u32) -> Option<MacAddr> {
    if length < 6 {
        return None;
    }
    let mac = MacAddr([
        address[0], address[1], address[2], address[3], address[4], address[5],
    ]);
    (!mac.is_unspecified()).then_some(mac)
}

fn port(value: u32) -> u16 {
    u16::from_be(value as u16)
}

fn ipv4(value: u32) -> Ipv4Addr {
    Ipv4Addr::from(value.to_ne_bytes())
}

fn tcp_state(value: u32) -> &'static str {
    match value {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
}

fn connection_address(ip: IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V4(ip) => format!("{ip}:{port}"),
        IpAddr::V6(ip) => format!("[{ip}]:{port}"),
    }
}

fn extended_table(is_tcp: bool, family: u32, table_class: u32) -> Option<Vec<u32>> {
    let mut size = 0u32;
    let first = unsafe {
        if is_tcp {
            GetExtendedTcpTable(
                None,
                &mut size,
                false,
                family,
                windows::Win32::NetworkManagement::IpHelper::TCP_TABLE_CLASS(table_class as i32),
                0,
            )
        } else {
            GetExtendedUdpTable(
                None,
                &mut size,
                false,
                family,
                windows::Win32::NetworkManagement::IpHelper::UDP_TABLE_CLASS(table_class as i32),
                0,
            )
        }
    };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != ERROR_SUCCESS.0 {
        return None;
    }
    if size == 0 {
        return Some(Vec::new());
    }

    // `Vec<u32>` gives the table structures a comfortable alignment.
    let mut buffer = vec![0u32; (size as usize).div_ceil(4)];
    let result = unsafe {
        if is_tcp {
            GetExtendedTcpTable(
                Some(buffer.as_mut_ptr().cast::<c_void>()),
                &mut size,
                false,
                family,
                windows::Win32::NetworkManagement::IpHelper::TCP_TABLE_CLASS(table_class as i32),
                0,
            )
        } else {
            GetExtendedUdpTable(
                Some(buffer.as_mut_ptr().cast::<c_void>()),
                &mut size,
                false,
                family,
                windows::Win32::NetworkManagement::IpHelper::UDP_TABLE_CLASS(table_class as i32),
                0,
            )
        }
    };
    if result != ERROR_SUCCESS.0 {
        return None;
    }
    Some(buffer)
}

pub(crate) fn tcp_connections_v4() -> Vec<Connection> {
    let Some(buffer) = extended_table(true, AF_INET.0 as u32, TCP_TABLE_OWNER_PID_ALL.0 as u32)
    else {
        return Vec::new();
    };
    if buffer.is_empty() {
        return Vec::new();
    }

    unsafe {
        let count = *buffer.as_ptr() as usize;
        let rows =
            (buffer.as_ptr() as *const u8).add(size_of::<u32>()) as *const MIB_TCPROW_OWNER_PID;
        (0..count)
            .map(|index| {
                let row = &*rows.add(index);
                Connection {
                    protocol: "tcp".to_owned(),
                    local_address: connection_address(
                        IpAddr::V4(ipv4(row.dwLocalAddr)),
                        port(row.dwLocalPort),
                    ),
                    remote_address: connection_address(
                        IpAddr::V4(ipv4(row.dwRemoteAddr)),
                        port(row.dwRemotePort),
                    ),
                    state: tcp_state(row.dwState).to_owned(),
                    inode: 0,
                    uid: None,
                }
            })
            .collect()
    }
}

pub(crate) fn tcp_connections_v6() -> Vec<Connection> {
    let Some(buffer) = extended_table(true, AF_INET6.0 as u32, TCP_TABLE_OWNER_PID_ALL.0 as u32)
    else {
        return Vec::new();
    };
    if buffer.is_empty() {
        return Vec::new();
    }

    unsafe {
        let count = *buffer.as_ptr() as usize;
        let rows =
            (buffer.as_ptr() as *const u8).add(size_of::<u32>()) as *const MIB_TCP6ROW_OWNER_PID;
        (0..count)
            .map(|index| {
                let row = &*rows.add(index);
                Connection {
                    protocol: "tcp6".to_owned(),
                    local_address: connection_address(
                        IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr)),
                        port(row.dwLocalPort),
                    ),
                    remote_address: connection_address(
                        IpAddr::V6(Ipv6Addr::from(row.ucRemoteAddr)),
                        port(row.dwRemotePort),
                    ),
                    state: tcp_state(row.dwState).to_owned(),
                    inode: 0,
                    uid: None,
                }
            })
            .collect()
    }
}

pub(crate) fn udp_connections_v4() -> Vec<Connection> {
    let Some(buffer) = extended_table(false, AF_INET.0 as u32, UDP_TABLE_OWNER_PID.0 as u32) else {
        return Vec::new();
    };
    if buffer.is_empty() {
        return Vec::new();
    }

    unsafe {
        let count = *buffer.as_ptr() as usize;
        let rows =
            (buffer.as_ptr() as *const u8).add(size_of::<u32>()) as *const MIB_UDPROW_OWNER_PID;
        (0..count)
            .map(|index| {
                let row = &*rows.add(index);
                Connection {
                    protocol: "udp".to_owned(),
                    local_address: connection_address(
                        IpAddr::V4(ipv4(row.dwLocalAddr)),
                        port(row.dwLocalPort),
                    ),
                    remote_address: "0.0.0.0:0".to_owned(),
                    state: "UNCONN".to_owned(),
                    inode: 0,
                    uid: None,
                }
            })
            .collect()
    }
}

pub(crate) fn udp_connections_v6() -> Vec<Connection> {
    let Some(buffer) = extended_table(false, AF_INET6.0 as u32, UDP_TABLE_OWNER_PID.0 as u32)
    else {
        return Vec::new();
    };
    if buffer.is_empty() {
        return Vec::new();
    }

    unsafe {
        let count = *buffer.as_ptr() as usize;
        let rows =
            (buffer.as_ptr() as *const u8).add(size_of::<u32>()) as *const MIB_UDP6ROW_OWNER_PID;
        (0..count)
            .map(|index| {
                let row = &*rows.add(index);
                Connection {
                    protocol: "udp6".to_owned(),
                    local_address: connection_address(
                        IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr)),
                        port(row.dwLocalPort),
                    ),
                    remote_address: "[::]:0".to_owned(),
                    state: "UNCONN".to_owned(),
                    inode: 0,
                    uid: None,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{connection_address, ipv4, neighbor_mac, neighbor_state, port, tcp_state};
    use std::net::{IpAddr, Ipv4Addr};
    use windows::Win32::Networking::WinSock::{
        NL_NEIGHBOR_STATE, NlnsDelay, NlnsIncomplete, NlnsMaximum, NlnsPermanent, NlnsProbe,
        NlnsReachable, NlnsStale, NlnsUnreachable,
    };

    #[test]
    fn ports_are_network_byte_order() {
        assert_eq!(port(0x5000), 80);
        assert_eq!(port(0x901f), 8080);
    }

    #[test]
    fn ipv4_addresses_are_network_byte_order() {
        assert_eq!(ipv4(0x0101a8c0), Ipv4Addr::new(192, 168, 1, 1));
    }

    #[test]
    fn formats_ipv6_with_brackets() {
        let address = IpAddr::V6(std::net::Ipv6Addr::LOCALHOST);
        assert_eq!(connection_address(address, 443), "[::1]:443");
    }

    #[test]
    fn maps_tcp_states() {
        assert_eq!(tcp_state(5), "ESTABLISHED");
        assert_eq!(tcp_state(11), "TIME_WAIT");
        assert_eq!(tcp_state(99), "UNKNOWN");
    }

    #[test]
    fn maps_neighbor_states() {
        use crate::NeighborState;

        assert_eq!(neighbor_state(NlnsUnreachable), Some(NeighborState::Failed));
        assert_eq!(
            neighbor_state(NlnsIncomplete),
            Some(NeighborState::Incomplete)
        );
        assert_eq!(neighbor_state(NlnsProbe), Some(NeighborState::Probe));
        assert_eq!(neighbor_state(NlnsDelay), Some(NeighborState::Delay));
        assert_eq!(neighbor_state(NlnsStale), Some(NeighborState::Stale));
        assert_eq!(
            neighbor_state(NlnsReachable),
            Some(NeighborState::Reachable)
        );
        assert_eq!(
            neighbor_state(NlnsPermanent),
            Some(NeighborState::Permanent)
        );
        assert_eq!(neighbor_state(NlnsMaximum), None);
        assert_eq!(
            neighbor_state(NL_NEIGHBOR_STATE(42)),
            Some(NeighborState::Other(42))
        );
    }

    #[test]
    fn parses_neighbor_mac_addresses() {
        let mut bytes = [0u8; 32];
        bytes[..6].copy_from_slice(&[0x00, 0x11, 0x22, 0x33, 0x44, 0x55]);
        assert_eq!(
            neighbor_mac(&bytes, 6).map(|mac| mac.to_string()),
            Some("00:11:22:33:44:55".to_owned())
        );
        assert_eq!(neighbor_mac(&bytes, 0), None);
        let zeros = [0u8; 32];
        assert_eq!(neighbor_mac(&zeros, 6), None);
    }
}
