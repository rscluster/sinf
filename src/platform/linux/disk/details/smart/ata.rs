use super::SmartData;
use std::fs::File;
use std::os::fd::AsRawFd;

const SG_IO: libc::c_ulong = 0x2285;
const SG_DXFER_FROM_DEV: i32 = -3;
const SG_INFO_CHECK: u32 = 0x1;
const HDIO_DRIVE_CMD: libc::c_ulong = 0x031f;

const ATA_SMART_READ_DATA: [u8; 12] = [
    0xa1, 0x08, 0x0e, 0xd0, 0x01, 0x00, 0x4f, 0xc2, 0x00, 0xb0, 0x00, 0x00,
];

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

const _: () = assert!(std::mem::size_of::<SgIoHdr>() == 88);

fn raw48(entry: &[u8]) -> u64 {
    let mut bytes = [0u8; 8];
    bytes[..6].copy_from_slice(&entry[5..11]);
    u64::from_le_bytes(bytes)
}

fn attribute(data: &[u8], id: u8) -> Option<&[u8]> {
    (0..30).find_map(|index| {
        let offset = 2 + index * 12;
        (data.get(offset).copied() == Some(id))
            .then(|| data.get(offset..offset + 12))
            .flatten()
    })
}

fn parse(data: &[u8], is_ssd: bool) -> SmartData {
    let temperature = attribute(data, 194)
        .or_else(|| attribute(data, 190))
        .map(|entry| entry[5])
        .filter(|value| (1..=127).contains(value))
        .map(f32::from);
    let power_on_hours = attribute(data, 9).map(|entry| raw48(entry) & 0x00ff_ffff);
    let reallocated_sectors = attribute(data, 5).map(|entry| raw48(entry) & 0xffff);
    let pending_sectors = attribute(data, 197).map(raw48);
    let media_errors = attribute(data, 198)
        .or_else(|| attribute(data, 187))
        .map(raw48);
    let wear_level_percent = is_ssd
        .then(|| attribute(data, 231).map(|entry| entry[3]))
        .flatten()
        .filter(|value| *value <= 100)
        .map(|value| f32::from(100 - value));
    SmartData {
        healthy: Some(pending_sectors.unwrap_or(0) == 0 && media_errors.unwrap_or(0) == 0),
        temperature_celsius: temperature,
        wear_level_percent,
        power_on_hours,
        reallocated_sectors,
        pending_sectors,
        media_errors,
    }
}

fn sg_io(file: &File) -> Option<[u8; 512]> {
    let mut data = [0u8; 512];
    let mut sense = [0u8; 32];
    let mut cdb = ATA_SMART_READ_DATA;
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

pub(super) fn read(device: &str, is_ssd: bool) -> Option<SmartData> {
    let device = format!("/dev/{device}");
    let file = File::open(device).ok()?;
    let data = sg_io(&file).or_else(|| hdio(&file))?;
    Some(parse(&data, is_ssd))
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn set_attribute(data: &mut [u8], index: usize, id: u8, current: u8, raw: [u8; 6]) {
        let offset = 2 + index * 12;
        data[offset] = id;
        data[offset + 3] = current;
        data[offset + 5..offset + 11].copy_from_slice(&raw);
    }

    #[test]
    fn parses_smart_attributes() {
        let mut data = [0u8; 512];
        set_attribute(&mut data, 0, 194, 100, [35, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 1, 9, 100, [210, 4, 0, 0, 0, 0]);
        set_attribute(&mut data, 2, 5, 100, [2, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 3, 197, 100, [0, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 4, 198, 100, [0, 0, 0, 0, 0, 0]);
        set_attribute(&mut data, 5, 231, 90, [0, 0, 0, 0, 0, 0]);

        let health = parse(&data, true);
        assert_eq!(health.healthy, Some(true));
        assert_eq!(health.temperature_celsius, Some(35.0));
        assert_eq!(health.power_on_hours, Some(1234));
        assert_eq!(health.reallocated_sectors, Some(2));
        assert_eq!(health.wear_level_percent, Some(10.0));
    }
}
