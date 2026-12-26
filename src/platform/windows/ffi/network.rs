use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::net::IpAddr;
use std::os::windows::ffi::OsStringExt;
use std::ptr::{NonNull, null_mut};

use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    GetIfTable2, GetUnicastIpAddressTable, IP_ADAPTER_ADDRESSES_LH, MIB_IF_ROW2, MIB_IF_TABLE2,
    MIB_UNICASTIPADDRESS_TABLE,
};
use windows::Win32::NetworkManagement::Ndis::{
    IF_OPER_STATUS, IfOperStatusDormant, IfOperStatusDown, IfOperStatusLowerLayerDown,
    IfOperStatusNotPresent, IfOperStatusTesting, IfOperStatusUnknown, IfOperStatusUp,
    MediaConnectStateConnected, MediaConnectStateDisconnected,
};
use windows::Win32::Networking::WinSock::SOCKET_ADDRESS;
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
};

use crate::{InterfaceOperationalState, IpNetwork, MacAddr};

/// Yields an interface name and its MAC address.
pub(crate) struct InterfaceAddressIterator {
    /// Head of the linked list.
    buf: *mut IP_ADAPTER_ADDRESSES_LH,
    /// Current adapter.
    adapter: *mut IP_ADAPTER_ADDRESSES_LH,
}

impl InterfaceAddressIterator {
    fn new() -> Self {
        Self {
            buf: null_mut(),
            adapter: null_mut(),
        }
    }
    unsafe fn realloc(mut self, size: libc::size_t) -> Result<Self, String> {
        let new_buf = unsafe { libc::realloc(self.buf as _, size) as *mut IP_ADAPTER_ADDRESSES_LH };
        if new_buf.is_null() {
            // Insufficient memory is available.
            Err("failed to allocate memory for IP_ADAPTER_ADDRESSES".to_string())
        } else {
            self.buf = new_buf;
            self.adapter = new_buf;
            Ok(self)
        }
    }
}

impl Drop for InterfaceAddressIterator {
    fn drop(&mut self) {
        unsafe {
            libc::free(self.buf as _);
        }
    }
}

fn get_interface_address_with_flags(
    flags: windows::Win32::NetworkManagement::IpHelper::GET_ADAPTERS_ADDRESSES_FLAGS,
) -> Result<InterfaceAddressIterator, String> {
    // https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getadaptersaddresses#remarks A 15k buffer is recommended.
    let mut size: u32 = 15 * 1024;
    let mut ret = ERROR_SUCCESS.0;
    let mut iterator = InterfaceAddressIterator::new();

    // https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getadaptersaddresses#examples Try to retrieve adapter information up to three times.
    for _ in 0..3 {
        unsafe {
            iterator = iterator.realloc(size as _)?;
            ret = GetAdaptersAddresses(
                AF_UNSPEC.0.into(),
                flags,
                None,
                Some(iterator.buf),
                &mut size,
            );
            if ret == ERROR_SUCCESS.0 {
                return Ok(iterator);
            } else if ret != ERROR_BUFFER_OVERFLOW.0 {
                break;
            }
        }
        // If the supplied memory size is too small to hold the adapter information, the returned size pointer indicates the required buffer size and the loop
    }

    Err(format!("GetAdaptersAddresses() failed with code {ret}"))
}

pub(crate) fn dns_servers() -> Vec<IpAddr> {
    let Ok(mut iterator) =
        get_interface_address_with_flags(GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_ANYCAST)
    else {
        return Vec::new();
    };

    let mut servers = Vec::new();
    let mut seen = HashSet::new();
    while !iterator.adapter.is_null() {
        unsafe {
            let adapter = iterator.adapter;
            iterator.adapter = (*adapter).Next;

            let mut dns = (*adapter).FirstDnsServerAddress;
            while !dns.is_null() {
                let address = (*dns).Address;
                if let Some(ip) = get_ip_address_from_socket_address_ptr(&address)
                    && seen.insert(ip)
                {
                    servers.push(ip);
                }
                dns = (*dns).Next;
            }
        }
    }
    servers
}

fn get_ip_address_from_socket_address_ptr(address: &SOCKET_ADDRESS) -> Option<IpAddr> {
    let socket_address = NonNull::new(address.lpSockaddr)?;
    get_ip_address_from_socket_address(socket_address)
}

/// Unicast IPv4/IPv6 networks grouped by interface index. Uses
/// `GetUnicastIpAddressTable` instead of `GetAdaptersAddresses`: on a fresh
/// process the former takes about a millisecond while the latter pays a
/// ~15 ms one-time initialization cost.
pub(crate) fn get_unicast_networks() -> HashMap<u32, HashSet<IpNetwork>> {
    let mut networks: HashMap<u32, HashSet<IpNetwork>> = HashMap::new();
    let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
    unsafe {
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut table).is_err() || table.is_null() {
            return networks;
        }
        let rows = (*table).Table.as_ptr();
        for index in 0..(*table).NumEntries {
            let row = &*rows.add(index as usize);
            let address_ptr = &row.Address as *const _ as *const SOCKADDR as *mut SOCKADDR;
            if let Some(socket_address) = NonNull::new(address_ptr)
                && let Some(addr) = get_ip_address_from_socket_address(socket_address)
            {
                networks
                    .entry(row.InterfaceIndex)
                    .or_default()
                    .insert(IpNetwork {
                        addr,
                        prefix: row.OnLinkPrefixLength,
                    });
            }
        }
        FreeMibTable(table as _);
    }
    networks
}

pub(crate) struct InterfaceRow {
    pub(crate) id: Vec<u16>,
    pub(crate) guid: windows::core::GUID,
    pub(crate) interface_index: u32,
    pub(crate) mac_addr: MacAddr,
    pub(crate) name: OsString,
    pub(crate) in_octets: u64,
    pub(crate) out_octets: u64,
    pub(crate) in_packets: u64,
    pub(crate) out_packets: u64,
    pub(crate) in_errors: u64,
    pub(crate) out_errors: u64,
    pub(crate) in_discards: u64,
    pub(crate) out_discards: u64,
    pub(crate) carrier: Option<bool>,
    pub(crate) mtu: u32,
    pub(crate) transmit_link_speed: u64,
    pub(crate) receive_link_speed: u64,
    pub(crate) physical_address_length: u32,
    pub(crate) connected: bool,
    pub(crate) oper_status: InterfaceOperationalState,
    /// `MIB_IF_ROW2::Type`; 71 (`IF_TYPE_IEEE80211`) marks Wi-Fi adapters.
    pub(crate) if_type: u32,
}

/// `IF_TYPE_IEEE80211` from the Windows `ipifcons.h` constants.
const IF_TYPE_IEEE80211: u32 = 71;

impl InterfaceRow {
    pub(crate) fn is_wireless(&self) -> bool {
        self.if_type == IF_TYPE_IEEE80211
    }
}

fn media_connect_state(
    value: windows::Win32::NetworkManagement::Ndis::NET_IF_MEDIA_CONNECT_STATE,
) -> Option<bool> {
    if value == MediaConnectStateConnected {
        Some(true)
    } else if value == MediaConnectStateDisconnected {
        Some(false)
    } else {
        None
    }
}

fn interface_id(row: &MIB_IF_ROW2) -> Vec<u16> {
    let guid = &row.InterfaceGuid;
    let mut id = Vec::with_capacity(10);
    id.push(guid.data2);
    id.push(guid.data3);
    id.extend(guid.data4.iter().map(|&value| value as u16));
    id
}

fn interface_name(row: &MIB_IF_ROW2) -> OsString {
    let len = row.Alias.iter().position(|&value| value == 0).unwrap_or(0);
    OsString::from_wide(&row.Alias[..len])
}

fn operational_state(value: IF_OPER_STATUS) -> InterfaceOperationalState {
    #[allow(nonstandard_style)]
    match value {
        IfOperStatusUp => InterfaceOperationalState::Up,
        IfOperStatusDown => InterfaceOperationalState::Down,
        IfOperStatusTesting => InterfaceOperationalState::Testing,
        IfOperStatusUnknown => InterfaceOperationalState::Unknown,
        IfOperStatusDormant => InterfaceOperationalState::Dormant,
        IfOperStatusNotPresent => InterfaceOperationalState::NotPresent,
        IfOperStatusLowerLayerDown => InterfaceOperationalState::LowerLayerDown,
        _ => InterfaceOperationalState::Other,
    }
}

pub(crate) fn interface_rows() -> Option<Vec<InterfaceRow>> {
    let mut table: *mut MIB_IF_TABLE2 = null_mut();

    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }

        let mut rows = Vec::new();
        let entries = (*table).Table.as_ptr();
        for index in 0..(*table).NumEntries {
            let row = &*entries.offset(index as _);
            let mut mac = [0u8; 6];
            let mac_len = (row.PhysicalAddressLength as usize).min(mac.len());
            mac[..mac_len].copy_from_slice(&row.PhysicalAddress[..mac_len]);
            rows.push(InterfaceRow {
                id: interface_id(row),
                guid: row.InterfaceGuid,
                interface_index: row.InterfaceIndex,
                mac_addr: MacAddr(mac),
                name: interface_name(row),
                in_octets: row.InOctets,
                out_octets: row.OutOctets,
                in_packets: row.InUcastPkts.saturating_add(row.InNUcastPkts),
                out_packets: row.OutUcastPkts.saturating_add(row.OutNUcastPkts),
                in_errors: row.InErrors,
                out_errors: row.OutErrors,
                in_discards: row.InDiscards,
                out_discards: row.OutDiscards,
                carrier: media_connect_state(row.MediaConnectState),
                mtu: row.Mtu,
                transmit_link_speed: row.TransmitLinkSpeed,
                receive_link_speed: row.ReceiveLinkSpeed,
                physical_address_length: row.PhysicalAddressLength,
                connected: row.MediaConnectState != MediaConnectStateDisconnected,
                oper_status: operational_state(row.OperStatus),
                if_type: row.Type,
            });
        }

        FreeMibTable(table as _);
        Some(rows)
    }
}

/// Converts a Windows socket address to an IP address.
pub(crate) fn get_ip_address_from_socket_address(
    socket_address: NonNull<SOCKADDR>,
) -> Option<IpAddr> {
    let socket_address_family = unsafe { socket_address.as_ref().sa_family };
    match socket_address_family {
        AF_INET => {
            let socket_address = unsafe { socket_address.cast::<SOCKADDR_IN>().as_ref() };
            let address = unsafe { socket_address.sin_addr.S_un.S_addr };
            let ipv4_address = IpAddr::from(address.to_ne_bytes());
            Some(ipv4_address)
        }
        AF_INET6 => {
            let socket_address = unsafe { socket_address.cast::<SOCKADDR_IN6>().as_ref() };
            let address = unsafe { socket_address.sin6_addr.u.Byte };
            let ipv6_address = IpAddr::from(address);
            Some(ipv6_address)
        }
        _ => None,
    }
}
