use windows::Win32::System::SystemInformation::{FIRMWARE_TABLE_PROVIDER, GetSystemFirmwareTable};

/// Retrieves the SMBIOS table through the Win32 API.
pub(crate) fn get_smbios_table() -> Option<Vec<u8>> {
    const PROVIDER: FIRMWARE_TABLE_PROVIDER = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));

    let size = unsafe { GetSystemFirmwareTable(PROVIDER, 0, None) };
    if size == 0 {
        return None;
    }

    let mut buffer = vec![0u8; size as usize];
    if unsafe { GetSystemFirmwareTable(PROVIDER, 0, Some(&mut buffer)) } == 0 {
        return None;
    }
    Some(buffer)
}
