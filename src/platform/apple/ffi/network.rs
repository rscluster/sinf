use std::ffi::{OsString, c_char, c_void};
use std::mem::{MaybeUninit, offset_of, size_of};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::ffi::OsStringExt;
use std::ptr::{self, null_mut};

use libc::{
    AF_INET, AF_INET6, AF_LINK, CTL_NET, IFDATA_GENERAL, IFMIB_IFDATA, IFNAMSIZ, NET_RT_FLAGS,
    NET_RT_IFLIST2, NETLINK_GENERIC, PF_LINK, PF_ROUTE, RTF_LLINFO, RTM_IFINFO2, if_indextoname,
    if_msghdr, if_msghdr2, ifmibdata, rt_msghdr, sockaddr, sockaddr_dl, sockaddr_in, sockaddr_in6,
    strlen, sysctl,
};

const RTA_DST: libc::c_int = 0x1;
const RTA_GATEWAY: libc::c_int = 0x2;
const RTA_BRD: libc::c_int = 0x80;

pub(crate) struct RouteInterface {
    pub(crate) index: libc::c_int,
    pub(crate) flags: libc::c_int,
    pub(crate) mtu: u64,
    pub(crate) baudrate: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct NetCounters {
    pub(crate) ibytes: u64,
    pub(crate) obytes: u64,
    pub(crate) ipackets: u64,
    pub(crate) opackets: u64,
    pub(crate) ierrors: u64,
    pub(crate) oerrors: u64,
    pub(crate) iqdrops: u64,
    pub(crate) imcasts: u64,
    pub(crate) omcasts: u64,
    pub(crate) collisions: u64,
    pub(crate) snd_drops: u64,
}

pub(crate) struct RawNeighbor {
    pub(crate) ip: IpAddr,
    pub(crate) mac_address: Option<[u8; 6]>,
    pub(crate) interface_index: Option<u16>,
    pub(crate) flags: libc::c_int,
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
    let snd_drops = u64::from(data.ifmd_snd_drops);
    let data = data.ifmd_data;
    Some(NetCounters {
        ibytes: data.ifi_ibytes,
        obytes: data.ifi_obytes,
        ipackets: data.ifi_ipackets,
        opackets: data.ifi_opackets,
        ierrors: data.ifi_ierrors,
        oerrors: data.ifi_oerrors,
        iqdrops: data.ifi_iqdrops,
        imcasts: data.ifi_imcasts,
        omcasts: data.ifi_omcasts,
        collisions: data.ifi_collisions,
        snd_drops,
    })
}

fn roundup_sockaddr(len: usize) -> usize {
    (len + 3) & !3
}

unsafe fn parse_neighbor_message(message: &[u8]) -> Option<RawNeighbor> {
    let header_size = size_of::<rt_msghdr>();
    if message.len() < header_size {
        return None;
    }
    // SAFETY: `message` is at least `size_of::<rt_msghdr>()` bytes long.
    let rtm = unsafe { ptr::read_unaligned(message.as_ptr().cast::<rt_msghdr>()) };
    let mut addr_offset = header_size;
    let mut bit = 1 as libc::c_int;
    let mut ip = None;
    let mut mac_address = None;
    let mut interface_index = None;

    while bit <= RTA_BRD && addr_offset + 2 <= message.len() {
        if (rtm.rtm_addrs & bit) != 0 {
            // SAFETY: `addr_offset` is within the message and at least a `sockaddr`
            // header is available.
            let sa = unsafe {
                ptr::read_unaligned(message.as_ptr().add(addr_offset).cast::<sockaddr>())
            };
            let sa_len = usize::from(sa.sa_len);
            if sa_len < 2 || addr_offset + sa_len > message.len() {
                break;
            }
            let addr_ptr = unsafe { message.as_ptr().add(addr_offset) };
            let family = libc::c_int::from(sa.sa_family);

            if bit == RTA_DST {
                match family {
                    AF_INET if sa_len >= size_of::<sockaddr_in>() => {
                        // SAFETY: Checked that the message contains a full `sockaddr_in`.
                        let sin = unsafe {
                            ptr::read_unaligned(addr_ptr.cast::<sockaddr_in>())
                        };
                        ip = Some(IpAddr::V4(Ipv4Addr::from(
                            sin.sin_addr.s_addr.to_ne_bytes(),
                        )));
                    }
                    AF_INET6 if sa_len >= size_of::<sockaddr_in6>() => {
                        // SAFETY: Checked that the message contains a full `sockaddr_in6`.
                        let sin6 = unsafe {
                            ptr::read_unaligned(addr_ptr.cast::<sockaddr_in6>())
                        };
                        ip = Some(IpAddr::V6(Ipv6Addr::from(sin6.sin6_addr.s6_addr)));
                    }
                    _ => {}
                }
            } else if bit == RTA_GATEWAY && family == AF_LINK && sa_len >= size_of::<sockaddr_dl>()
            {
                // SAFETY: Checked that the message contains a full `sockaddr_dl` header.
                let sdl = unsafe { ptr::read_unaligned(addr_ptr.cast::<sockaddr_dl>()) };
                let index = sdl.sdl_index;
                if index != 0 {
                    interface_index = Some(index);
                }
                let name_len = usize::from(sdl.sdl_nlen);
                let addr_len = usize::from(sdl.sdl_alen);
                let data_offset = offset_of!(sockaddr_dl, sdl_data);
                if name_len
                    .checked_add(addr_len)
                    .is_some_and(|end| end <= sa_len.saturating_sub(data_offset))
                    && addr_len == 6
                {
                    // SAFETY: The bounds above ensure the link-layer address lies
                    // inside the current sockaddr and inside the message.
                    let data = unsafe {
                        std::slice::from_raw_parts(
                            addr_ptr.add(data_offset + name_len),
                            addr_len,
                        )
                    };
                    let mut mac = [0u8; 6];
                    mac.copy_from_slice(data);
                    mac_address = Some(mac);
                }
            }

            let advance = roundup_sockaddr(sa_len);
            if advance == 0 {
                break;
            }
            addr_offset = addr_offset.saturating_add(advance);
        }
        bit <<= 1;
    }

    ip.map(|ip| RawNeighbor {
        ip,
        mac_address,
        interface_index,
        flags: rtm.rtm_flags,
    })
}

pub(crate) fn raw_neighbors() -> Vec<RawNeighbor> {
    let mib = &mut [CTL_NET, PF_ROUTE, 0, 0, NET_RT_FLAGS, RTF_LLINFO];

    let len = unsafe {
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
            return Vec::new();
        }
        len
    };
    if len == 0 {
        return Vec::new();
    }

    let mut buf = vec![0u8; len];
    let mut actual_len = len;
    let result = unsafe {
        sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            buf.as_mut_ptr() as *mut c_void,
            &mut actual_len,
            null_mut(),
            0,
        )
    };
    if result < 0 || actual_len > buf.len() {
        return Vec::new();
    }
    buf.truncate(actual_len);

    let mut neighbors = Vec::new();
    let mut offset = 0usize;
    let header_size = size_of::<rt_msghdr>();
    while offset + header_size <= buf.len() {
        // SAFETY: Bounds were checked above.
        let rtm = unsafe {
            ptr::read_unaligned(buf.as_ptr().add(offset).cast::<rt_msghdr>())
        };
        let msg_len = usize::from(rtm.rtm_msglen);
        if msg_len < header_size || offset + msg_len > buf.len() {
            break;
        }
        // SAFETY: The slice is bounded by the message length obtained from the kernel.
        if let Some(neighbor) =
            unsafe { parse_neighbor_message(&buf[offset..offset + msg_len]) }
        {
            neighbors.push(neighbor);
        }
        offset += msg_len;
    }
    neighbors
}
