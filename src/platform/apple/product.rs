use crate::Error;
use crate::sys::ffi::system::sysctl_string;
#[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
use crate::sys::io_platform;

pub(crate) struct ProductInner;

impl ProductInner {
    pub(crate) fn family() -> Result<String, Error> {
        sysctl_string(b"hw.model\0")
            .ok_or_else(|| Error::Other("failed to retrieve product family".into()))
    }

    pub(crate) fn name() -> Result<String, Error> {
        if let Ok(family) = Self::family() {
            return Ok(family);
        }

        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        {
            io_platform::product_name()
                .ok_or_else(|| Error::Other("failed to retrieve product name".into()))
        }
        #[cfg(not(all(target_os = "macos", not(feature = "apple-sandbox"))))]
        {
            Err(Error::Unsupported)
        }
    }

    pub(crate) fn serial_number() -> Result<String, Error> {
        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        {
            io_platform::serial_number()
                .ok_or_else(|| Error::Other("failed to retrieve product serial number".into()))
        }
        #[cfg(not(all(target_os = "macos", not(feature = "apple-sandbox"))))]
        {
            Err(Error::Unsupported)
        }
    }

    pub(crate) fn stock_keeping_unit() -> Result<String, Error> {
        Err(Error::Unsupported)
    }

    pub(crate) fn uuid() -> Result<String, Error> {
        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        {
            io_platform::uuid()
                .ok_or_else(|| Error::Other("failed to retrieve product uuid".into()))
        }
        #[cfg(not(all(target_os = "macos", not(feature = "apple-sandbox"))))]
        {
            Err(Error::Unsupported)
        }
    }

    pub(crate) fn version() -> Result<String, Error> {
        #[cfg(all(target_os = "macos", not(feature = "apple-sandbox")))]
        {
            io_platform::version()
                .ok_or_else(|| Error::Other("failed to retrieve product version".into()))
        }
        #[cfg(not(all(target_os = "macos", not(feature = "apple-sandbox"))))]
        {
            Err(Error::Unsupported)
        }
    }

    pub(crate) fn vendor_name() -> Result<String, Error> {
        crate::Motherboard::new()?
            .vendor_name()
            .ok_or_else(|| Error::Other("failed to retrieve vendor name".into()))
    }
}
