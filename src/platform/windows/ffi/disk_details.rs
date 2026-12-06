//! Windows-specific disk layout, identity, I/O and health FFI.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::read_unaligned;

use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ACCESS_RIGHTS, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DISK_PERFORMANCE, DRIVE_LAYOUT_INFORMATION_EX, GPT_BASIC_DATA_ATTRIBUTE_READ_ONLY,
    IOCTL_DISK_GET_DRIVE_LAYOUT_EX, IOCTL_DISK_PERFORMANCE, IOCTL_STORAGE_GET_DEVICE_NUMBER,
    IOCTL_STORAGE_PREDICT_FAILURE, IOCTL_STORAGE_QUERY_PROPERTY, NVMeDataTypeLogPage,
    PARTITION_STYLE_GPT, PropertyStandardQuery, ProtocolTypeNvme, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_DEVICE_MANAGEMENT_STATUS, STORAGE_DEVICE_NUMBER, STORAGE_DISK_HEALTH_STATUS,
    STORAGE_PREDICT_FAILURE, STORAGE_PROPERTY_QUERY, STORAGE_PROTOCOL_DATA_DESCRIPTOR,
    STORAGE_PROTOCOL_SPECIFIC_DATA, StorageDeviceManagementStatus, StorageDeviceProperty,
    StorageDeviceProtocolSpecificProperty,
};
use windows::core::PCWSTR;

use crate::DiskIo;

use super::HandleWrapper;

const NVME_HEALTH_LOG_PAGE: u32 = 0x02;
const STORAGE_BUFFER_SIZE: usize = 4096;
const ERROR_INSUFFICIENT_BUFFER_CODE: u32 = ERROR_INSUFFICIENT_BUFFER.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StorageDeviceNumberInfo {
    pub(crate) device_number: u32,
    pub(crate) partition_number: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StorageDeviceInfo {
    pub(crate) vendor: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) firmware: Option<String>,
    pub(crate) serial: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DriveLayoutPartition {
    pub(crate) number: u32,
    pub(crate) start_offset: u64,
    pub(crate) length: u64,
    pub(crate) read_only: bool,
}

pub(crate) fn open_physical_drive(number: u32) -> Option<HandleWrapper> {
    let path = format!(r"\\.\PhysicalDrive{number}");
    let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let handle = match unsafe {
        CreateFileW(
            PCWSTR::from_raw(path.as_ptr()),
            FILE_ACCESS_RIGHTS(0).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
    } {
        Ok(handle) => handle,
        Err(_error) => {
            sinf_debug!("open_physical_drive({number}) failed: {_error:?}");
            return None;
        }
    };
    HandleWrapper::new(handle)
}

#[cfg(feature = "hardware")]
pub(crate) fn physical_drive_size(handle: &HandleWrapper) -> Option<u64> {
    use windows::Win32::System::Ioctl::{GET_LENGTH_INFORMATION, IOCTL_DISK_GET_LENGTH_INFO};

    let mut length = GET_LENGTH_INFORMATION::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_DISK_GET_LENGTH_INFO,
            None,
            0,
            Some(&mut length as *mut _ as *mut c_void),
            size_of::<GET_LENGTH_INFORMATION>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    (length.Length >= 0).then_some(length.Length as u64)
}

pub(crate) fn storage_device_number(handle: &HandleWrapper) -> Option<StorageDeviceNumberInfo> {
    let mut number = STORAGE_DEVICE_NUMBER::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_GET_DEVICE_NUMBER,
            None,
            0,
            Some(&mut number as *mut _ as *mut c_void),
            size_of::<STORAGE_DEVICE_NUMBER>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    if (returned as usize) < size_of::<STORAGE_DEVICE_NUMBER>() {
        return None;
    }
    Some(StorageDeviceNumberInfo {
        device_number: number.DeviceNumber,
        partition_number: number.PartitionNumber,
    })
}

pub(crate) fn drive_layout(handle: &HandleWrapper) -> Vec<DriveLayoutPartition> {
    // The layout query does not reliably report the required size on the
    // first (probe) call, so start with a buffer large enough for the usual
    // 128-partition GPT layout and retry if Windows asks for more.
    let mut buffer = vec![0u64; 8192]; // 64 KiB, 8-byte aligned
    let mut returned = 0u32;
    let mut size = (buffer.len() * 8) as u32;
    loop {
        match unsafe {
            DeviceIoControl(
                handle.raw(),
                IOCTL_DISK_GET_DRIVE_LAYOUT_EX,
                None,
                0,
                Some(buffer.as_mut_ptr().cast()),
                size,
                Some(&mut returned),
                None,
            )
        } {
            Ok(()) => break,
            Err(error) if error.code().0 as u32 == ERROR_INSUFFICIENT_BUFFER_CODE => {
                let required = returned.max(size.saturating_mul(2));
                buffer = vec![0u64; (required as usize).div_ceil(8)];
                size = (buffer.len() * 8) as u32;
            }
            Err(_error) => {
                sinf_debug!("drive_layout query failed: {_error:?}");
                return Vec::new();
            }
        }
    }

    let layout = unsafe { &*(buffer.as_ptr() as *const DRIVE_LAYOUT_INFORMATION_EX) };
    let mut partitions = Vec::with_capacity(layout.PartitionCount as usize);
    let entries = layout.PartitionEntry.as_ptr();
    for index in 0..layout.PartitionCount as usize {
        let partition = unsafe { &*entries.add(index) };
        if partition.PartitionNumber == 0 {
            continue;
        }
        let read_only = partition.PartitionStyle == PARTITION_STYLE_GPT
            && (unsafe { partition.Anonymous.Gpt.Attributes }.0
                & GPT_BASIC_DATA_ATTRIBUTE_READ_ONLY.0)
                != 0;
        partitions.push(DriveLayoutPartition {
            number: partition.PartitionNumber,
            start_offset: partition.StartingOffset.max(0) as u64,
            length: partition.PartitionLength.max(0) as u64,
            read_only,
        });
    }
    partitions
}

pub(crate) fn storage_device_info(handle: &HandleWrapper) -> Option<StorageDeviceInfo> {
    let mut buffer = vec![0u8; STORAGE_BUFFER_SIZE];
    let returned = query_property(handle, StorageDeviceProperty, &mut buffer)?;
    if (returned as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return None;
    }
    let descriptor = unsafe { read_unaligned(buffer.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };

    let string = |offset: u32| {
        let offset = offset as usize;
        if offset == 0 || offset >= returned as usize {
            return None;
        }
        let end = buffer[offset..returned as usize]
            .iter()
            .position(|&value| value == 0)
            .map(|position| offset + position)
            .unwrap_or(returned as usize);
        (!buffer[offset..end].is_empty()).then(|| {
            String::from_utf8_lossy(&buffer[offset..end])
                .trim()
                .to_owned()
        })
    };

    Some(StorageDeviceInfo {
        vendor: string(descriptor.VendorIdOffset),
        model: string(descriptor.ProductIdOffset),
        firmware: string(descriptor.ProductRevisionOffset),
        serial: string(descriptor.SerialNumberOffset),
    })
}

pub(crate) fn storage_health_status(handle: &HandleWrapper) -> Option<bool> {
    let mut buffer = vec![0u8; STORAGE_BUFFER_SIZE];
    let returned = query_property(handle, StorageDeviceManagementStatus, &mut buffer)?;
    if (returned as usize) < size_of::<STORAGE_DEVICE_MANAGEMENT_STATUS>() {
        return None;
    }
    let status =
        unsafe { read_unaligned(buffer.as_ptr() as *const STORAGE_DEVICE_MANAGEMENT_STATUS) };
    health_to_bool(status.Health)
}

fn health_to_bool(health: STORAGE_DISK_HEALTH_STATUS) -> Option<bool> {
    match health.0 {
        1 => Some(false), // DiskHealthUnhealthy
        3 => Some(true),  // DiskHealthHealthy
        0 | 2 => None,    // Unknown / Warning
        _ => None,
    }
}

pub(crate) fn predict_failure(handle: &HandleWrapper) -> Option<(bool, Vec<u8>)> {
    let mut failure = STORAGE_PREDICT_FAILURE::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_PREDICT_FAILURE,
            None,
            0,
            Some(&mut failure as *mut _ as *mut c_void),
            size_of::<STORAGE_PREDICT_FAILURE>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    Some((failure.PredictFailure != 0, failure.VendorSpecific.to_vec()))
}

pub(crate) fn nvme_health_log(handle: &HandleWrapper) -> Option<Vec<u8>> {
    #[repr(C)]
    struct ProtocolQuery {
        query: STORAGE_PROPERTY_QUERY,
        protocol: STORAGE_PROTOCOL_SPECIFIC_DATA,
    }

    let query = ProtocolQuery {
        query: STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProtocolSpecificProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        },
        protocol: STORAGE_PROTOCOL_SPECIFIC_DATA {
            ProtocolType: ProtocolTypeNvme,
            DataType: NVMeDataTypeLogPage.0 as u32,
            ProtocolDataRequestValue: NVME_HEALTH_LOG_PAGE,
            ProtocolDataRequestSubValue: 0,
            ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32,
            ProtocolDataLength: 512,
            FixedProtocolReturnData: 0,
            ProtocolDataRequestSubValue2: 0,
            ProtocolDataRequestSubValue3: 0,
            ProtocolDataRequestSubValue4: 0,
        },
    };

    let mut buffer = vec![0u64; (size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>() + 512).div_ceil(8)];
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const ProtocolQuery as *const c_void),
            size_of::<ProtocolQuery>() as u32,
            Some(buffer.as_mut_ptr().cast()),
            (buffer.len() * 8) as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    if (returned as usize) < size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>() {
        return None;
    }

    let descriptor = unsafe { &*(buffer.as_ptr() as *const STORAGE_PROTOCOL_DATA_DESCRIPTOR) };
    let data_offset = descriptor.ProtocolSpecificData.ProtocolDataOffset as usize;
    let data_length = descriptor.ProtocolSpecificData.ProtocolDataLength as usize;
    if data_length == 0 {
        return None;
    }
    let buffer_start = buffer.as_ptr() as usize;
    let start = buffer_start + data_offset;
    let end = start + data_length.min(512);
    let buffer_end = buffer_start + buffer.len() * 8;
    if start < buffer_start || end > buffer_end {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(start as *const u8, end - start) };
    Some(bytes.to_vec())
}

pub(crate) fn disk_io(handle: &HandleWrapper) -> Option<DiskIo> {
    let mut performance = DISK_PERFORMANCE::default();
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_DISK_PERFORMANCE,
            None,
            0,
            Some(&mut performance as *mut _ as *mut c_void),
            size_of::<DISK_PERFORMANCE>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;

    let io_time_100ns = performance.ReadTime.max(0) + performance.WriteTime.max(0);
    Some(DiskIo {
        read_bytes: performance.BytesRead.max(0) as u64,
        write_bytes: performance.BytesWritten.max(0) as u64,
        read_operations: performance.ReadCount as u64,
        write_operations: performance.WriteCount as u64,
        io_time_ms: (io_time_100ns / 10_000) as u64,
        weighted_io_time_ms: (io_time_100ns / 10_000) as u64,
    })
}

fn query_property(
    handle: &HandleWrapper,
    property: windows::Win32::System::Ioctl::STORAGE_PROPERTY_ID,
    buffer: &mut [u8],
) -> Option<u32> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: property,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut returned = 0u32;
    let result = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const c_void),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(buffer.as_mut_ptr().cast()),
            buffer.len() as u32,
            Some(&mut returned),
            None,
        )
    };
    match result {
        Ok(()) => Some(returned),
        Err(error) if error.code().0 as u32 == ERROR_INSUFFICIENT_BUFFER_CODE => Some(returned),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::health_to_bool;
    use windows::Win32::System::Ioctl::{
        DiskHealthHealthy, DiskHealthUnhealthy, DiskHealthUnknown, DiskHealthWarning,
    };

    #[test]
    fn maps_health_status() {
        assert_eq!(health_to_bool(DiskHealthHealthy), Some(true));
        assert_eq!(health_to_bool(DiskHealthUnhealthy), Some(false));
        assert_eq!(health_to_bool(DiskHealthWarning), None);
        assert_eq!(health_to_bool(DiskHealthUnknown), None);
    }
}
