#[macro_use]
mod macros;

mod debug;
pub(crate) mod error;
#[cfg(any(feature = "system", feature = "disk", feature = "hardware"))]
pub(crate) mod impl_get_set;
#[cfg(feature = "serde")]
mod serde;
pub(crate) mod utils;
