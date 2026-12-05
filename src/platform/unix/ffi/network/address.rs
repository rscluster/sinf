use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr;

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe fn read_sockaddr<T>(sa: *const libc::sockaddr) -> T {
    unsafe { (sa as *const T).read_unaligned() }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
unsafe fn read_sockaddr<T>(sa: *const libc::sockaddr) -> T {
    unsafe {
        let available = usize::from((*sa).sa_len);
        let len = available.min(size_of::<T>());
        let mut out = std::mem::MaybeUninit::<T>::zeroed();
        ptr::copy_nonoverlapping(sa.cast::<u8>(), out.as_mut_ptr().cast::<u8>(), len);
        out.assume_init()
    }
}

pub(super) fn sockaddr_to_network_addr(sa: *const libc::sockaddr) -> Option<IpAddr> {
    if sa.is_null() {
        return None;
    }
    unsafe {
        let family = ptr::addr_of!((*sa).sa_family).read_unaligned() as libc::c_int;
        match family {
            libc::AF_INET => {
                let sin: libc::sockaddr_in = read_sockaddr(sa);
                Some(IpAddr::V4(Ipv4Addr::from(
                    sin.sin_addr.s_addr.to_ne_bytes(),
                )))
            }
            libc::AF_INET6 => {
                let sin6: libc::sockaddr_in6 = read_sockaddr(sa);
                Some(IpAddr::V6(Ipv6Addr::from(sin6.sin6_addr.s6_addr)))
            }
            _ => None,
        }
    }
}
