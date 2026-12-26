use crate::Error;
use crate::hardware::{Hardware, HardwareRefreshKind};

pub(crate) fn load() -> Result<Hardware, Error> {
    Err(Error::Unsupported)
}

pub(crate) fn load_specifics(_kind: HardwareRefreshKind) -> Result<Hardware, Error> {
    Err(Error::Unsupported)
}
