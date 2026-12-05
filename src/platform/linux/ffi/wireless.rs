use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

const IFNAMSIZ: usize = 16;
const SIOCGIWESSID: libc::c_ulong = 0x8B1B;

#[repr(C)]
#[derive(Clone, Copy)]
struct IwPoint {
    pointer: *mut libc::c_void,
    length: u16,
    flags: u16,
}

#[repr(C)]
union IwReqData {
    essid: IwPoint,
}

#[repr(C)]
struct IwReq {
    ifr_name: [libc::c_char; IFNAMSIZ],
    u: IwReqData,
}

pub(crate) fn ssid(name: &str) -> Option<String> {
    if name.len() >= IFNAMSIZ {
        return None;
    }
    let mut essid = [0u8; 33];
    // SAFETY: `IwReq` is a plain C structure for which all-zeroes is a valid value.
    let mut request: IwReq = unsafe { std::mem::zeroed() };
    for (dst, src) in request.ifr_name.iter_mut().zip(name.as_bytes()) {
        *dst = *src as libc::c_char;
    }
    request.u.essid.pointer = essid.as_mut_ptr() as *mut libc::c_void;
    request.u.essid.length = (essid.len() - 1) as u16;

    // SAFETY: `socket` either returns a valid descriptor or a negative value.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
    if fd < 0 {
        return None;
    }
    // SAFETY: `fd` was just created and is not owned elsewhere.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: the request and its ESSID buffer outlive the ioctl call.
    let result = unsafe { libc::ioctl(fd.as_raw_fd(), SIOCGIWESSID, &mut request) };
    if result < 0 {
        return None;
    }
    // SAFETY: on success the driver sets the ESSID length in the request.
    let length = unsafe { request.u.essid.length as usize }.min(essid.len());
    let value = String::from_utf8_lossy(&essid[..length]);
    let value = value.trim_matches('\0').trim();
    (!value.is_empty()).then(|| value.to_owned())
}
