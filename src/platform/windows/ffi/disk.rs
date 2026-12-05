use std::ffi::OsString;
use std::mem::{MaybeUninit, size_of};
use std::os::windows::ffi::OsStringExt;

use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ACCESS_RIGHTS, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, FindFirstVolumeW, FindNextVolumeW, FindVolumeClose,
    GetDiskFreeSpaceExW, GetDriveTypeW, GetFileInformationByHandle, GetLogicalDriveStringsW,
    GetVolumeInformationW, GetVolumePathNamesForVolumeNameW,
};
use windows::Win32::Storage::FileSystem::{
    BusType1394, BusTypeFileBackedVirtual, BusTypeMmc, BusTypeSd, BusTypeUsb,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE,
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_PROPERTY_QUERY, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
};
use windows::Win32::System::SystemServices::FILE_READ_ONLY_VOLUME;
use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE,
};
use windows::core::{Error, HRESULT, PCWSTR};

use super::HandleWrapper;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DriveType {
    Cdrom,
    Fixed,
    Other,
    Remote,
    Removable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiskDeviceKind {
    DiskImage,
    External,
    Hdd,
    Ssd,
    Unknown,
}

/// Copies the first zero-terminated wide string in `buf`.
fn from_zero_terminated(buf: &[u16]) -> Vec<u16> {
    let end = buf
        .iter()
        .position(|&x| x == 0)
        .map_or(buf.len(), |position| position + 1);
    buf[..end].to_vec()
}

// Volume names are realistically no longer than 44 characters, but the Microsoft documentation example also uses MAX_PATH.
const VOLUME_NAME_SIZE: usize = MAX_PATH as usize + 1;

const ERROR_NO_MORE_FILES: HRESULT = windows::Win32::Foundation::ERROR_NO_MORE_FILES.to_hresult();
const ERROR_MORE_DATA: HRESULT = windows::Win32::Foundation::ERROR_MORE_DATA.to_hresult();

/// Returns a list of zero-terminated wide strings containing volume GUID paths.
pub(crate) fn get_volume_guid_paths() -> Vec<Vec<u16>> {
    let mut volume_names = Vec::new();
    unsafe {
        let mut buf = Box::new([0u16; VOLUME_NAME_SIZE]);
        let Ok(handle) = FindFirstVolumeW(&mut buf[..]) else {
            sinf_debug!(
                "Error: FindFirstVolumeW() = {:?}",
                Error::from_thread().code()
            );
            return Vec::new();
        };
        volume_names.push(from_zero_terminated(&buf[..]));
        loop {
            if FindNextVolumeW(handle, &mut buf[..]).is_err() {
                if Error::from_thread().code() != ERROR_NO_MORE_FILES {
                    sinf_debug!("Error: FindNextVolumeW = {}", Error::from_thread().code());
                }
                break;
            }
            volume_names.push(from_zero_terminated(&buf[..]));
        }
        if FindVolumeClose(handle).is_err() {
            sinf_debug!("Error: FindVolumeClose = {:?}", Error::from_thread().code());
        };
    }
    volume_names
}

/// Given a volume GUID path (`\\?\{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}\`), returns all volume paths (drive letters and mount paths) associated with it as
pub(crate) fn get_volume_path_names_for_volume_name(volume_guid_path: &[u16]) -> Vec<Vec<u16>> {
    let volume_guid_path = PCWSTR::from_raw(volume_guid_path.as_ptr());

    // The initial buffer size is a guess.
    let mut path_names_buf = vec![0u16; MAX_PATH as usize];
    let mut path_names_output_size = 0u32;
    for _ in 0..10 {
        let volume_path_names = unsafe {
            GetVolumePathNamesForVolumeNameW(
                volume_guid_path,
                Some(path_names_buf.as_mut_slice()),
                &mut path_names_output_size,
            )
        };
        let code = volume_path_names.map_err(|_| Error::from_thread().code());
        match code {
            Ok(()) => break,
            Err(ERROR_MORE_DATA) => {
                // A larger buffer is required; path_names_output_size holds its size.
                path_names_buf = vec![0u16; path_names_output_size as usize];
                continue;
            }
            Err(_e) => {
                sinf_debug!("Error: GetVolumePathNamesForVolumeNameW() = {}", _e);
                return Vec::new();
            }
        }
    }

    // path_names_buf contains multiple zero-terminated wide strings.
    let mut path_names = Vec::new();
    let mut buf = &path_names_buf[..];
    while !buf.is_empty() && buf[0] != 0 {
        let path = from_zero_terminated(buf);
        buf = &buf[path.len()..];
        path_names.push(path);
    }
    path_names
}

pub(crate) fn get_logical_drive_strings() -> Vec<Vec<u16>> {
    unsafe {
        let required = GetLogicalDriveStringsW(None);

        if required == 0 {
            sinf_debug!(
                "GetLogicalDriveStringsW failed: {:?}",
                windows::core::Error::from_thread().code()
            );
            return Vec::new();
        }

        // The return value of `GetLogicalDriveStringsW` does not include '\0'
        let mut buffer = vec![0u16; required as usize + 1];

        for _ in 0..3 {
            let len = GetLogicalDriveStringsW(Some(&mut buffer));

            if len == 0 {
                sinf_debug!(
                    "GetLogicalDriveStringsW failed: {:?}",
                    windows::core::Error::from_thread().code()
                );
                return Vec::new();
            }

            if len as usize <= buffer.len() {
                // `GetLogicalDriveStringsW` returns a multi-string: '\0' terminates a string, and an additional '\0' terminates the list.
                return buffer[..(len as usize)]
                    .split_inclusive(|w| *w == 0)
                    .filter(|s| s.len() > 1) // A length of 1 or less means only `\0` is present
                    .map(|s| s.to_vec())
                    .collect();
            }

            buffer.resize(len as usize + 1, 0);
        }

        sinf_debug!("GetLogicalDriveStringsW failed after 3 retries");
        Vec::new()
    }
}

pub(crate) fn get_drive_size(mount_point: &[u16]) -> Option<(u64, u64)> {
    let mut total_size = 0;
    let mut available_space = 0;
    let lpdirectoryname = PCWSTR::from_raw(mount_point.as_ptr());
    if unsafe {
        GetDiskFreeSpaceExW(
            lpdirectoryname,
            None,
            Some(&mut total_size),
            Some(&mut available_space),
        )
    }
    .is_ok()
    {
        Some((total_size, available_space))
    } else {
        None
    }
}

// Returns a tuple of (name, file system, read-only flag).
pub(crate) fn get_volume_information(volume: &[u16]) -> Option<(OsString, OsString, bool)> {
    let volume = PCWSTR::from_raw(volume.as_ptr());
    let mut name = [0u16; MAX_PATH as usize + 1];
    let mut file_system = [0u16; 32];
    let mut flags = 0;
    let volume_info_res = unsafe {
        GetVolumeInformationW(
            volume,
            Some(&mut name),
            None,
            None,
            Some(&mut flags),
            Some(&mut file_system),
        )
    }
    .is_ok();

    if volume_info_res {
        let name = os_string_from_zero_terminated(&name);
        let file_system = os_string_from_zero_terminated(&file_system);
        let is_read_only = (flags & FILE_READ_ONLY_VOLUME) != 0;

        Some((name, file_system, is_read_only))
    } else {
        sinf_debug!(
            "Error: GetVolumeInformationW = {:?}",
            windows::core::Error::from_thread().code()
        );
        None
    }
}

pub(crate) fn get_volume_serial_number(path: &[u16]) -> Option<u32> {
    unsafe {
        if let Some(handle) = HandleWrapper::new_from_file(
            path,
            FILE_ACCESS_RIGHTS(0),
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_FLAG_BACKUP_SEMANTICS,
        ) {
            let mut info = MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();

            if GetFileInformationByHandle(handle.raw(), info.as_mut_ptr()).is_ok() {
                Some(info.assume_init().dwVolumeSerialNumber)
            } else {
                None
            }
        } else {
            None
        }
    }
}

pub(crate) fn drive_type(path: &[u16]) -> DriveType {
    match unsafe { GetDriveTypeW(PCWSTR::from_raw(path.as_ptr())) } {
        DRIVE_CDROM => DriveType::Cdrom,
        DRIVE_FIXED => DriveType::Fixed,
        DRIVE_REMOTE => DriveType::Remote,
        DRIVE_REMOVABLE => DriveType::Removable,
        _ => DriveType::Other,
    }
}

pub(crate) fn open_volume(device_path: &[u16]) -> Option<HandleWrapper> {
    HandleWrapper::new_from_file(
        device_path,
        Default::default(),
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        Default::default(),
    )
}

pub(crate) fn get_disk_kind(handle: &HandleWrapper) -> DiskDeviceKind {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut device_descriptor: STORAGE_DEVICE_DESCRIPTOR = unsafe { std::mem::zeroed() };
    let mut dw_size = 0;

    let ret = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const STORAGE_PROPERTY_QUERY as *const _),
            size_of::<STORAGE_PROPERTY_QUERY>() as _,
            Some(&mut device_descriptor as *mut STORAGE_DEVICE_DESCRIPTOR as *mut _),
            size_of::<STORAGE_DEVICE_DESCRIPTOR>() as _,
            Some(&mut dw_size),
            None,
        )
        .is_ok()
    };

    if ret {
        #[allow(non_upper_case_globals)]
        match device_descriptor.BusType {
            BusTypeFileBackedVirtual => {
                return DiskDeviceKind::DiskImage;
            }
            BusType1394 | BusTypeMmc | BusTypeSd | BusTypeUsb => {
                return DiskDeviceKind::External;
            }
            _ => {}
        }
    }

    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut seek_penalty_descriptor: DEVICE_SEEK_PENALTY_DESCRIPTOR = unsafe { std::mem::zeroed() };
    let mut dw_size = 0;

    let ret = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const STORAGE_PROPERTY_QUERY as *const _),
            size_of::<STORAGE_PROPERTY_QUERY>() as _,
            Some(&mut seek_penalty_descriptor as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR as *mut _),
            size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as _,
            Some(&mut dw_size),
            None,
        )
        .is_ok()
    };

    if ret && dw_size == size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32 {
        // BOOLEAN is a bool in windows 0.62 and a u8 in 0.101.
        #[allow(clippy::unnecessary_cast)]
        let incurs_seek_penalty = seek_penalty_descriptor.IncursSeekPenalty as u8;
        if incurs_seek_penalty != 0 {
            DiskDeviceKind::Hdd
        } else {
            DiskDeviceKind::Ssd
        }
    } else {
        DiskDeviceKind::Unknown
    }
}

/// Returns the total number of bytes read and written by the volume at the specified device path, as a tuple.
pub(crate) fn get_disk_io(handle: &HandleWrapper) -> Option<(u64, u64)> {
    let mut disk_perf = DISK_PERFORMANCE::default();
    let mut bytes_returned = 0;

    unsafe {
        // See <https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-ioctl_disk_performance> for reference documentation.
        DeviceIoControl(
            handle.raw(),
            IOCTL_DISK_PERFORMANCE,
            None, // Must be None per the documentation.
            0,
            Some(&mut disk_perf as *mut _ as _),
            size_of::<DISK_PERFORMANCE>() as u32,
            Some(&mut bytes_returned),
            None,
        )
    }
    .inspect_err(|_err| {
        sinf_debug!(
            "Error: DeviceIoControl(IOCTL_DISK_PERFORMANCE) = {:?}",
            _err
        );
    })
    .ok()?;

    Some((
        disk_perf.BytesRead.try_into().ok()?,
        disk_perf.BytesWritten.try_into().ok()?,
    ))
}

fn os_string_from_zero_terminated(name: &[u16]) -> OsString {
    let len = name.iter().position(|&x| x == 0).unwrap_or(name.len());
    OsString::from_wide(&name[..len])
}

#[cfg(test)]
mod tests {
    use super::from_zero_terminated;

    #[test]
    fn from_zero_terminated_keeps_terminator() {
        assert_eq!(
            from_zero_terminated(&[b'A' as u16, b'B' as u16, 0, 0]),
            [65, 66, 0]
        );
    }

    #[test]
    fn from_zero_terminated_without_nul_keeps_entire_buffer() {
        assert_eq!(from_zero_terminated(&[1, 2, 3]), [1, 2, 3]);
    }

    #[test]
    fn from_zero_terminated_empty_buffer() {
        assert_eq!(from_zero_terminated(&[]), Vec::<u16>::new());
    }
}
