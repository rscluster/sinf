use std::ffi::{OsString, c_char, c_void};
use std::mem::{MaybeUninit, size_of};
use std::os::unix::ffi::OsStringExt;
use std::ptr::null_mut;

use libc::{
    CTL_NET, IFDATA_GENERAL, IFMIB_IFDATA, IFNAMSIZ, NET_RT_IFLIST2, NETLINK_GENERIC, PF_LINK,
    PF_ROUTE, RTM_IFINFO2, if_indextoname, if_msghdr, if_msghdr2, ifmibdata, strlen, sysctl,
};

pub(crate) struct RouteInterface {
    pub(crate) index: libc::c_int,
    pub(crate) flags: libc::c_int,
    pub(crate) mtu: u64,
    pub(crate) baudrate: u64,
}

pub(crate) struct NetCounters {
    pub(crate) ibytes: u64,
    pub(crate) obytes: u64,
    pub(crate) ipackets: u64,
    pub(crate) opackets: u64,
    pub(crate) ierrors: u64,
    pub(crate) oerrors: u64,
}

#[allow(clippy::cast_ptr_alignment)]
#[allow(clippy::needless_late_init)]
pub(crate) fn interfaces() -> Option<Vec<RouteInterface>> {
    let mib = &mut [CTL_NET, PF_ROUTE, 0, 0, NET_RT_IFLIST2, 0];

    unsafe {
        let mut len = 0;
        if sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            null_mut(),
            &mut len,
            null_mut(),
            0,
        ) < 0
        {
            return None;
        }

        let mut buf = vec![0u8; len];
        if sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            buf.as_mut_ptr() as *mut c_void,
            &mut len,
            null_mut(),
            0,
        ) < 0
        {
            return None;
        }

        let mut interfaces = Vec::new();
        let start = buf.as_ptr() as *const c_char;
        let limit = start.add(len);
        let mut next = start;

        while next < limit {
            let message = next as *const if_msghdr;
            next = next.offset((*message).ifm_msglen as isize);
            if (*message).ifm_type != RTM_IFINFO2 as u8 {
                continue;
            }

            let info = message as *const if_msghdr2;
            interfaces.push(RouteInterface {
                index: (*info).ifm_index as libc::c_int,
                flags: (*info).ifm_flags,
                mtu: (*info).ifm_data.ifi_mtu as u64,
                baudrate: (*info).ifm_data.ifi_baudrate,
            });
        }

        Some(interfaces)
    }
}

pub(crate) fn interface_name(index: libc::c_int) -> Option<OsString> {
    let mut name = vec![0u8; IFNAMSIZ + 6];
    let result = unsafe { if_indextoname(index as _, name.as_mut_ptr() as _) };
    if result.is_null() {
        return None;
    }
    let len = unsafe { strlen(result) };
    name.truncate(len);
    Some(OsString::from_vec(name))
}

pub(crate) fn interface_counters(index: libc::c_int) -> Option<NetCounters> {
    let mut mib = [
        CTL_NET,
        PF_LINK,
        NETLINK_GENERIC,
        IFMIB_IFDATA,
        index,
        IFDATA_GENERAL,
    ];
    let mut data = MaybeUninit::<ifmibdata>::uninit();
    let mut len = size_of::<ifmibdata>();

    let result = unsafe {
        sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            data.as_mut_ptr() as *mut c_void,
            &mut len,
            null_mut(),
            0,
        )
    };
    if result < 0 {
        return None;
    }

    let data = unsafe { data.assume_init() };
    let data = data.ifmd_data;
    Some(NetCounters {
        ibytes: data.ifi_ibytes,
        obytes: data.ifi_obytes,
        ipackets: data.ifi_ipackets,
        opackets: data.ifi_opackets,
        ierrors: data.ifi_ierrors,
        oerrors: data.ifi_oerrors,
    })
}
