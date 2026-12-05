use std::ffi::CStr;
use std::marker::PhantomData;
use std::net::IpAddr;
use std::ptr::null_mut;

use crate::MacAddr;

pub(crate) mod address;

use self::address::sockaddr_to_network_addr;

/// Yields an interface name and address.
pub(crate) struct InterfaceAddress {
    /// Pointer to the first element of the linked list.
    buf: *mut libc::ifaddrs,
}

impl Drop for InterfaceAddress {
    fn drop(&mut self) {
        // Safety: `buf` is never NULL when this struct is constructed.
        unsafe {
            libc::freeifaddrs(self.buf);
        }
    }
}

impl InterfaceAddress {
    pub(crate) fn new() -> Option<Self> {
        let mut ifap = null_mut();
        if unsafe { retry_eintr!(libc::getifaddrs(&mut ifap)) } == 0 && !ifap.is_null() {
            Some(Self { buf: ifap })
        } else {
            sinf_debug!("`getifaddrs` failed");
            None
        }
    }

    pub(crate) fn iter(&self) -> InterfaceAddressIterator<'_> {
        InterfaceAddressIterator {
            ifap: self.buf,
            _phantom: PhantomData,
        }
    }
}

pub(crate) struct InterfaceAddressIterator<'a> {
    ifap: *mut libc::ifaddrs,
    _phantom: PhantomData<&'a ()>,
}

pub(crate) struct InterfaceAddressHelper {
    ifap: *mut libc::ifaddrs,
}

impl InterfaceAddressHelper {
    fn addr(&self) -> &libc::ifaddrs {
        // Safety: `ifap` is valid for the lifetime of this body and is not mutated.
        unsafe { &*self.ifap }
    }

    pub(crate) fn name(&self) -> Option<&CStr> {
        let name = self.addr().ifa_name;
        if name.is_null() {
            return None;
        }
        // Safety: `ifa_name` is a NUL-terminated interface name.
        Some(unsafe { CStr::from_ptr(name) })
    }

    pub(crate) fn ip(&self) -> Option<IpAddr> {
        sockaddr_to_network_addr(self.addr().ifa_addr)
    }

    pub(crate) fn netmask(&self) -> Option<IpAddr> {
        sockaddr_to_network_addr(self.addr().ifa_netmask)
    }

    pub(crate) fn mac_addr(&self) -> Option<MacAddr> {
        unsafe { parse_interface_address(self.addr()) }
    }
}

impl<'a> Iterator for InterfaceAddressIterator<'a> {
    type Item = InterfaceAddressHelper;

    fn next(&mut self) -> Option<Self::Item> {
        if self.ifap.is_null() {
            return None;
        }
        let ifap = self.ifap;
        // Safety: `ifap` is non-null and points into the active `ifaddrs` list.
        self.ifap = unsafe { (*ifap).ifa_next };
        Some(InterfaceAddressHelper { ifap })
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "ios"
))]
impl From<&libc::sockaddr_dl> for MacAddr {
    fn from(value: &libc::sockaddr_dl) -> Self {
        let sdl_data = value.sdl_data;
        // Interface name length, without a trailing NUL.
        let sdl_nlen = value.sdl_nlen as usize;
        // Guard against reading out of bounds.
        if sdl_nlen + 5 < 12 {
            MacAddr([
                sdl_data[sdl_nlen] as u8,
                sdl_data[sdl_nlen + 1] as u8,
                sdl_data[sdl_nlen + 2] as u8,
                sdl_data[sdl_nlen + 3] as u8,
                sdl_data[sdl_nlen + 4] as u8,
                sdl_data[sdl_nlen + 5] as u8,
            ])
        } else {
            MacAddr::UNSPECIFIED
        }
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "ios"
))]
unsafe fn parse_interface_address(ifap: &libc::ifaddrs) -> Option<MacAddr> {
    let sock_addr = ifap.ifa_addr;
    if sock_addr.is_null() {
        return None;
    }
    unsafe {
        match (*sock_addr).sa_family as libc::c_int {
            libc::AF_LINK => {
                let addr = sock_addr as *const libc::sockaddr_dl;
                Some(MacAddr::from(&*addr))
            }
            _ => None,
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe fn parse_interface_address(ifap: &libc::ifaddrs) -> Option<MacAddr> {
    use libc::sockaddr_ll;

    let sock_addr = ifap.ifa_addr;
    if sock_addr.is_null() {
        return None;
    }
    unsafe {
        match (*sock_addr).sa_family as libc::c_int {
            libc::AF_PACKET => {
                let addr = sock_addr as *const sockaddr_ll;
                // Take the first six bytes.
                let [addr @ .., _, _] = (*addr).sll_addr;
                Some(MacAddr(addr))
            }
            _ => None,
        }
    }
}
