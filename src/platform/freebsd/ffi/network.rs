use libc::c_int;
use std::mem::MaybeUninit;

use super::system::get_sys_value;

pub(crate) struct InterfaceInfo {
    pub(crate) name: [libc::c_char; libc::IFNAMSIZ],
    pub(crate) flags: c_int,
    pub(crate) mtu: u32,
    pub(crate) baudrate: u64,
    pub(crate) link_state: u8,
    pub(crate) ibytes: u64,
    pub(crate) obytes: u64,
    pub(crate) ipackets: u64,
    pub(crate) opackets: u64,
    pub(crate) ierrors: u64,
    pub(crate) oerrors: u64,
}

pub(crate) fn interface_count() -> Option<c_int> {
    let mut count: c_int = 0;
    if get_sys_value(
        &[
            libc::CTL_NET,
            libc::PF_LINK,
            libc::NETLINK_GENERIC,
            libc::IFMIB_SYSTEM,
            libc::IFMIB_IFCOUNT,
        ],
        &mut count,
    ) {
        Some(count)
    } else {
        None
    }
}

pub(crate) fn interface_info(row: c_int) -> Option<InterfaceInfo> {
    let mib = [
        libc::CTL_NET,
        libc::PF_LINK,
        libc::NETLINK_GENERIC,
        libc::IFMIB_IFDATA,
        row,
        libc::IFDATA_GENERAL,
    ];

    let mut data: libc::ifmibdata = unsafe { MaybeUninit::zeroed().assume_init() };
    if !get_sys_value(&mib, &mut data) {
        return None;
    }

    let ifmd_data = data.ifmd_data;
    Some(InterfaceInfo {
        name: data.ifmd_name,
        flags: data.ifmd_flags,
        mtu: ifmd_data.ifi_mtu,
        baudrate: ifmd_data.ifi_baudrate,
        link_state: ifmd_data.ifi_link_state,
        ibytes: ifmd_data.ifi_ibytes,
        obytes: ifmd_data.ifi_obytes,
        ipackets: ifmd_data.ifi_ipackets,
        opackets: ifmd_data.ifi_opackets,
        ierrors: ifmd_data.ifi_ierrors,
        oerrors: ifmd_data.ifi_oerrors,
    })
}
