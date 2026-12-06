/// # Safety
/// Implement only for SMBIOS struct types with initialized bytes.
pub(crate) unsafe trait SMBIOSType {}

// Described in table 11 of the standard.
#[cfg(feature = "system")]
#[repr(C, packed)]
pub(crate) struct SMBIOSUuid {
    pub(crate) time_low: u32,
    pub(crate) time_mid: u16,
    pub(crate) time_hi_and_version: u16,
    pub(crate) clock_seq_hi_and_reserved: u8,
    pub(crate) clock_seq_low: u8,
    pub(crate) node: [u8; 6],
}

#[cfg(feature = "system")]
impl std::fmt::Display for SMBIOSUuid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            u32::from_le(self.time_low),
            u16::from_le(self.time_mid),
            u16::from_le(self.time_hi_and_version),
            self.clock_seq_hi_and_reserved,
            self.clock_seq_low,
            self.node[0],
            self.node[1],
            self.node[2],
            self.node[3],
            self.node[4],
            self.node[5],
        )
    }
}

#[cfg(feature = "hardware")]
#[repr(C, packed)]
pub(crate) struct SMBIOSBiosInformation {
    pub(crate) _type: u8,
    pub(crate) length: u8,
    pub(crate) _handle: u16,
    pub(crate) vendor: u8,
    pub(crate) version: u8,
    pub(crate) _starting_address_segment: u16,
    pub(crate) release_date: u8,
}

// Safety: `SMBIOSBiosInformation` is `#[repr(C, packed)]` and holds only plain data fields.
#[cfg(feature = "hardware")]
unsafe impl SMBIOSType for SMBIOSBiosInformation {}

#[cfg(feature = "hardware")]
#[repr(C, packed)]
pub(crate) struct SMBIOSSystemEnclosure {
    pub(crate) _type: u8,
    pub(crate) length: u8,
    pub(crate) _handle: u16,
    pub(crate) manufacturer: u8,
    pub(crate) enclosure_type: u8,
    pub(crate) version: u8,
    pub(crate) serial_number: u8,
    pub(crate) asset_tag: u8,
}

// Safety: `SMBIOSSystemEnclosure` is `#[repr(C, packed)]` and holds only plain data fields.
#[cfg(feature = "hardware")]
unsafe impl SMBIOSType for SMBIOSSystemEnclosure {}

#[cfg(feature = "system")]
#[repr(C, packed)]
pub(crate) struct SMBIOSSystemInformation {
    pub(crate) _type: u8,
    pub(crate) length: u8,
    pub(crate) _handle: u16,
    pub(crate) manufacturer: u8,
    pub(crate) product_name: u8,
    pub(crate) version: u8,
    pub(crate) serial_number: u8,
    pub(crate) uuid: SMBIOSUuid,
    pub(crate) wake_up_type: u8,
    pub(crate) sku_number: u8,
    pub(crate) family: u8,
}

// Safety: `SMBIOSSystemInformation` is `#[repr(C, packed)]` and holds only plain data fields.
#[cfg(feature = "system")]
unsafe impl SMBIOSType for SMBIOSSystemInformation {}

#[cfg(feature = "system")]
#[repr(C, packed)]
pub(crate) struct SMBIOSBaseboardInformation {
    pub(crate) _type: u8,
    pub(crate) length: u8,
    pub(crate) _handle: u16,
    pub(crate) manufacturer: u8,
    pub(crate) product_name: u8,
    pub(crate) version: u8,
    pub(crate) serial_number: u8,
}

// Safety: `SMBIOSBaseboardInformation` is `#[repr(C, packed)]` and holds only plain data fields.
#[cfg(feature = "system")]
unsafe impl SMBIOSType for SMBIOSBaseboardInformation {}

/// Copies an SMBIOS structure out of a byte buffer.
pub(crate) fn read_struct<T: SMBIOSType>(data: &[u8]) -> Option<T> {
    if data.len() < std::mem::size_of::<T>() {
        return None;
    }

    // Safety: the bounds check above and `T: SMBIOSType` guarantee a valid read.
    Some(unsafe { std::ptr::read_unaligned(data.as_ptr() as *const _) })
}
