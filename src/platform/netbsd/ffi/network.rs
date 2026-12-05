use std::ffi::CStr;
use std::ptr::null_mut;

pub(crate) struct InterfaceAddress {
    /// Pointer to the first element in the linked list.
    buf: *mut libc::ifaddrs,
    /// Pointer to the current `ifaddrs` struct.
    ifap: *mut libc::ifaddrs,
}

impl InterfaceAddress {
    pub(crate) fn new() -> Option<Self> {
        let mut ifap = null_mut();
        if unsafe { retry_eintr!(libc::getifaddrs(&mut ifap)) } == 0 && !ifap.is_null() {
            Some(Self { buf: ifap, ifap })
        } else {
            None
        }
    }
}

impl Drop for InterfaceAddress {
    fn drop(&mut self) {
        unsafe {
            libc::freeifaddrs(self.buf);
        }
    }
}

impl Iterator for InterfaceAddress {
    type Item = InterfaceAddressHelper;

    fn next(&mut self) -> Option<Self::Item> {
        unsafe {
            if self.ifap.is_null() {
                return None;
            }
            let ifap = self.ifap;
            self.ifap = (*ifap).ifa_next;
            Some(InterfaceAddressHelper { ifap })
        }
    }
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

    pub(crate) fn flags(&self) -> libc::c_uint {
        self.addr().ifa_flags
    }

    pub(crate) fn is_link(&self) -> bool {
        let addr = self.addr().ifa_addr;
        !addr.is_null() && unsafe { (*addr).sa_family as libc::c_int } == libc::AF_LINK
    }

    pub(crate) fn data(&self) -> Option<InterfaceData> {
        let data = self.addr().ifa_data;
        if data.is_null() {
            return None;
        }

        // Safety: for link-layer entries, `ifa_data` points to a valid `if_data`.
        let data = unsafe { &*(data as *const libc::if_data) };
        Some(InterfaceData {
            mtu: data.ifi_mtu,
            baudrate: data.ifi_baudrate,
            link_state: data.ifi_link_state,
            ibytes: data.ifi_ibytes,
            obytes: data.ifi_obytes,
            ipackets: data.ifi_ipackets,
            opackets: data.ifi_opackets,
            ierrors: data.ifi_ierrors,
            oerrors: data.ifi_oerrors,
        })
    }
}

pub(crate) struct InterfaceData {
    pub(crate) mtu: u64,
    pub(crate) baudrate: u64,
    pub(crate) link_state: libc::c_int,
    pub(crate) ibytes: u64,
    pub(crate) obytes: u64,
    pub(crate) ipackets: u64,
    pub(crate) opackets: u64,
    pub(crate) ierrors: u64,
    pub(crate) oerrors: u64,
}
