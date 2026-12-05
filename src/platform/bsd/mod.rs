#[cfg(feature = "system")]
pub(crate) mod ffi;

cfg_select! {
    feature = "component" => {
        pub(crate) mod component;
    }
    _ => {}
}
cfg_select! {
    feature = "system" => {
        pub mod system_common;
    }
    _ => {}
}
cfg_select! {
    feature = "network" => {
        pub(crate) mod network;

        pub(crate) use self::network::*;
    }
    _ => {}
}

// Kept visible so `rustfmt` can format all files.
#[cfg(any())]
mod component;
#[cfg(any())]
mod ffi;
#[cfg(any())]
mod gpu;
#[cfg(any())]
mod network;
#[cfg(any())]
mod system_common;
