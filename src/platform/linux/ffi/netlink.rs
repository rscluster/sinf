use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub(crate) const NLM_F_REQUEST: u16 = 1;
pub(crate) const NLM_F_DUMP: u16 = 0x300;
const NLMSG_ERROR: u16 = 2;
const NLMSG_DONE: u16 = 3;
const AF_NETLINK: libc::c_int = 16;

#[repr(C)]
struct SockaddrNl {
    nl_family: libc::sa_family_t,
    nl_pad: u16,
    nl_pid: u32,
    nl_groups: u32,
}

#[cfg(feature = "network")]
fn align(buffer: &mut Vec<u8>) {
    while !buffer.len().is_multiple_of(4) {
        buffer.push(0);
    }
}

pub(crate) fn push_u16(buffer: &mut Vec<u8>, value: u16) {
    buffer.extend_from_slice(&value.to_ne_bytes());
}

pub(crate) fn push_u32(buffer: &mut Vec<u8>, value: u32) {
    buffer.extend_from_slice(&value.to_ne_bytes());
}

#[cfg(feature = "network")]
pub(crate) fn attribute(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut attribute = Vec::with_capacity(data.len() + 8);
    push_u16(&mut attribute, (data.len() + 4) as u16);
    push_u16(&mut attribute, kind);
    attribute.extend_from_slice(data);
    align(&mut attribute);
    attribute
}

pub(crate) fn attributes(data: &[u8]) -> Vec<(u16, &[u8])> {
    let mut output = Vec::new();
    let mut offset = 0;
    while offset + 4 <= data.len() {
        let length = u16::from_ne_bytes([data[offset], data[offset + 1]]) as usize;
        let kind = u16::from_ne_bytes([data[offset + 2], data[offset + 3]]) & 0x3fff;
        if length < 4 || offset + length > data.len() {
            break;
        }
        output.push((kind, &data[offset + 4..offset + length]));
        offset += (length + 3) & !3;
    }
    output
}

pub(crate) struct Netlink {
    fd: OwnedFd,
    sequence: u32,
}

impl Netlink {
    pub(crate) fn open(protocol: libc::c_int) -> Option<Self> {
        let fd = unsafe { libc::socket(AF_NETLINK, libc::SOCK_RAW, protocol) };
        if fd < 0 {
            return None;
        }
        // SAFETY: `fd` was just created and is not owned elsewhere.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let address = SockaddrNl {
            nl_family: AF_NETLINK as libc::sa_family_t,
            nl_pad: 0,
            nl_pid: 0,
            nl_groups: 0,
        };
        let result = unsafe {
            libc::bind(
                fd.as_raw_fd(),
                &address as *const _ as *const libc::sockaddr,
                std::mem::size_of::<SockaddrNl>() as libc::socklen_t,
            )
        };
        if result != 0 {
            return None;
        }
        Some(Self { fd, sequence: 1 })
    }

    pub(crate) fn request(
        &mut self,
        message_type: u16,
        flags: u16,
        payload: &[u8],
    ) -> Option<Vec<Vec<u8>>> {
        let sequence = self.sequence;
        self.sequence = self.sequence.wrapping_add(1);
        let mut message = Vec::with_capacity(16 + payload.len());
        push_u32(&mut message, 0);
        push_u16(&mut message, message_type);
        push_u16(&mut message, flags);
        push_u32(&mut message, sequence);
        push_u32(&mut message, 0);
        message.extend_from_slice(payload);
        let length = message.len() as u32;
        message[0..4].copy_from_slice(&length.to_ne_bytes());

        let sent = unsafe {
            libc::send(
                self.fd.as_raw_fd(),
                message.as_ptr() as *const _,
                message.len(),
                0,
            )
        };
        if sent < 0 {
            return None;
        }

        let mut output = Vec::new();
        let mut buffer = vec![0u8; 65_536];
        loop {
            let size = unsafe {
                libc::recv(
                    self.fd.as_raw_fd(),
                    buffer.as_mut_ptr() as *mut _,
                    buffer.len(),
                    0,
                )
            };
            if size <= 0 {
                return None;
            }
            let mut offset = 0;
            let size = size as usize;
            while offset + 16 <= size {
                let length =
                    u32::from_ne_bytes(buffer[offset..offset + 4].try_into().ok()?) as usize;
                let kind = u16::from_ne_bytes(buffer[offset + 4..offset + 6].try_into().ok()?);
                if length < 16 || offset + length > size {
                    break;
                }
                let payload = &buffer[offset + 16..offset + length];
                if kind == NLMSG_ERROR {
                    let code = payload
                        .get(0..4)
                        .and_then(|value| value.try_into().ok())
                        .map(i32::from_ne_bytes)
                        .unwrap_or(-1);
                    if code != 0 {
                        return None;
                    }
                } else if kind == NLMSG_DONE {
                    return Some(output);
                } else {
                    output.push(payload.to_vec());
                    if flags & NLM_F_DUMP == 0 {
                        return Some(output);
                    }
                }
                offset += (length + 3) & !3;
            }
        }
    }
}
