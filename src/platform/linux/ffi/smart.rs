use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;

// `libc::Ioctl` is `c_ulong` on glibc but `c_int` on musl and Android.
const NVME_IOCTL_ADMIN_CMD: libc::Ioctl = 0xC048_4E41_u32 as libc::Ioctl;
const ADMIN_GET_LOG_PAGE: u8 = 0x02;
const SMART_LOG_PAGE: u32 = 0x02;

const SG_IO: libc::Ioctl = 0x2285;
const SG_DXFER_FROM_DEV: i32 = -3;
const SG_INFO_CHECK: u32 = 0x1;
const HDIO_DRIVE_CMD: libc::Ioctl = 0x031f;

const ATA_SMART_READ_DATA: [u8; 12] = [
    0xa1, 0x08, 0x0e, 0xd0, 0x01, 0x00, 0x4f, 0xc2, 0x00, 0xb0, 0x00, 0x00,
];

#[repr(C)]
struct NvmePassthruCmd {
    opcode: u8,
    flags: u8,
    rsvd1: u16,
    nsid: u32,
    cdw2: u32,
    cdw3: u32,
    metadata: u64,
    addr: u64,
    metadata_len: u32,
    data_len: u32,
    cdw10: u32,
    cdw11: u32,
    cdw12: u32,
    cdw13: u32,
    cdw14: u32,
    cdw15: u32,
    timeout_ms: u32,
    result: u32,
}

const _: () = assert!(std::mem::size_of::<NvmePassthruCmd>() == 72);

#[repr(C)]
struct SgIoHdr {
    interface_id: i32,
    dxfer_direction: i32,
    cmd_len: u8,
    mx_sb_len: u8,
    iovec_count: u16,
    dxfer_len: u32,
    dxferp: *mut libc::c_void,
    cmdp: *mut u8,
    sbp: *mut u8,
    timeout: u32,
    flags: u32,
    pack_id: i32,
    usr_ptr: *mut libc::c_void,
    status: u8,
    masked_status: u8,
    msg_status: u8,
    sb_len_wr: u8,
    host_status: u16,
    driver_status: u16,
    resid: i32,
    duration: u32,
    info: u32,
}

// `sg_io_hdr` stores four pointers, so its size follows the target pointer width.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<SgIoHdr>() == 88);
#[cfg(target_pointer_width = "32")]
const _: () = assert!(std::mem::size_of::<SgIoHdr>() == 64);

pub(crate) fn nvme_smart_log(path: &Path) -> Option<[u8; 512]> {
    let file = File::open(path).ok()?;
    let mut data = [0u8; 512];
    // SAFETY: `NvmePassthruCmd` is a plain C structure for which all-zeroes is a valid value.
    let mut command: NvmePassthruCmd = unsafe { std::mem::zeroed() };
    command.opcode = ADMIN_GET_LOG_PAGE;
    command.nsid = u32::MAX;
    command.addr = data.as_mut_ptr() as u64;
    command.data_len = data.len() as u32;
    command.cdw10 = SMART_LOG_PAGE | ((data.len() as u32 / 4 - 1) << 16);
    // SAFETY: `data` is valid for `command.data_len` bytes during the ioctl call.
    let result = unsafe {
        libc::ioctl(
            file.as_raw_fd(),
            NVME_IOCTL_ADMIN_CMD,
            &mut command as *mut NvmePassthruCmd,
        )
    };
    (result >= 0).then_some(data)
}

pub(crate) fn ata_smart_data(path: &Path) -> Option<[u8; 512]> {
    let file = File::open(path).ok()?;
    sg_io(&file).or_else(|| hdio(&file))
}

fn sg_io(file: &File) -> Option<[u8; 512]> {
    let mut data = [0u8; 512];
    let mut sense = [0u8; 32];
    let mut cdb = ATA_SMART_READ_DATA;
    // SAFETY: `SgIoHdr` is a plain C structure for which all-zeroes is a valid value.
    let mut header: SgIoHdr = unsafe { std::mem::zeroed() };
    header.interface_id = i32::from(b'S');
    header.dxfer_direction = SG_DXFER_FROM_DEV;
    header.cmd_len = cdb.len() as u8;
    header.mx_sb_len = sense.len() as u8;
    header.dxfer_len = data.len() as u32;
    header.dxferp = data.as_mut_ptr().cast();
    header.cmdp = cdb.as_mut_ptr();
    header.sbp = sense.as_mut_ptr();
    header.timeout = 5_000;
    // SAFETY: all buffers referenced by the header outlive the ioctl call.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), SG_IO, &mut header as *mut SgIoHdr) };
    if result < 0 || header.status != 0 || header.info & SG_INFO_CHECK != 0 || header.resid != 0 {
        return None;
    }
    Some(data)
}

fn hdio(file: &File) -> Option<[u8; 512]> {
    let mut buffer = [0u8; 4 + 512];
    buffer[0] = 0xb0;
    buffer[1] = 0x00;
    buffer[2] = 0xd0;
    buffer[3] = 0x01;
    // SAFETY: `buffer` is valid for the duration of the ioctl call.
    let result = unsafe {
        libc::ioctl(
            file.as_raw_fd(),
            HDIO_DRIVE_CMD,
            buffer.as_mut_ptr() as *mut libc::c_void,
        )
    };
    if result < 0 {
        return None;
    }
    buffer[4..].try_into().ok()
}
