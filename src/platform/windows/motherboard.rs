use crate::Error;

use super::ffi::{SMBIOSBaseboardInformation, get_smbios_table};
use super::smbios::{parse_smbios, string_value};

pub(crate) struct MotherboardInner {
    smbios_table: Vec<u8>,
}

impl MotherboardInner {
    pub(crate) fn new() -> Result<Self, Error> {
        get_smbios_table()
            .map(|smbios_table| Self { smbios_table })
            .ok_or_else(|| Error::Other("failed to instantiate Motherboard".into()))
    }

    fn field(&self, index: impl FnOnce(&SMBIOSBaseboardInformation) -> u8) -> Option<String> {
        let (info, strings) = parse_smbios::<SMBIOSBaseboardInformation>(&self.smbios_table, 2)?;
        string_value(&strings, index(&info))
    }

    pub(crate) fn asset_tag(&self) -> Option<String> {
        self.field(|info| info.asset_tag)
    }

    pub(crate) fn name(&self) -> Option<String> {
        self.field(|info| info.product_name)
    }

    pub(crate) fn vendor_name(&self) -> Option<String> {
        self.field(|info| info.manufacturer)
    }

    pub(crate) fn version(&self) -> Option<String> {
        self.field(|info| info.version)
    }

    pub(crate) fn serial_number(&self) -> Option<String> {
        self.field(|info| info.serial_number)
    }
}
