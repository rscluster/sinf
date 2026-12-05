#[allow(unused_imports)]
pub(crate) use crate::platform::unix::ffi::errno::{clear_errno, libc_errno};

cfg_select! {
    feature = "disk" => {
        pub(crate) struct DisksInner {
            pub(crate) disks: Vec<crate::Disk>,
        }

        impl DisksInner {
            pub(crate) fn into_vec(self) -> Vec<crate::Disk> {
                self.disks
            }
        }
    }
    _ => {}
}

pub(crate) mod ffi;

#[cfg(feature = "network")]
pub(crate) mod network;

cfg_select! {
    feature = "user" => {
        // On iOS the apple module supplies its own `UserInner` and `get_users` stubs, so `unix::users` is unused there.
        #[cfg(not(target_os = "ios"))]
        pub(crate) mod users;
        pub(crate) mod groups;
    }
    _ => {}
}

pub(crate) mod utils;

// Kept visible so rustfmt can format these modules.
#[cfg(any())]
mod groups;
#[cfg(any())]
mod users;
