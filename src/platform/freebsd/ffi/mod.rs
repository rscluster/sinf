#![allow(non_camel_case_types, dead_code)]

#[cfg(any(feature = "disk", feature = "network", feature = "system"))]
pub(crate) mod utils;

#[cfg(any(
    feature = "component",
    feature = "disk",
    feature = "network",
    feature = "system"
))]
pub(crate) mod system;

#[cfg(feature = "system")]
pub(crate) mod process;

#[cfg(feature = "disk")]
pub(crate) mod disk;

#[cfg(feature = "network")]
pub(crate) mod network;
