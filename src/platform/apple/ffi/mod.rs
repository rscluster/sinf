#[cfg(feature = "disk")]
pub(crate) mod disk;
#[cfg(feature = "gpu")]
pub(crate) mod gpu;
#[cfg(any(
    feature = "gpu",
    all(target_os = "macos", feature = "disk"),
    all(
        target_os = "macos",
        feature = "system",
        not(feature = "apple-sandbox")
    ),
    all(
        target_os = "macos",
        feature = "component",
        not(feature = "apple-sandbox")
    )
))]
pub(crate) mod io_kit;
#[cfg(any(
    feature = "system",
    all(
        target_os = "macos",
        feature = "component",
        not(feature = "apple-sandbox"),
        any(target_arch = "x86", target_arch = "x86_64")
    )
))]
#[cfg_attr(not(feature = "system"), allow(dead_code))]
pub(crate) mod mach;
#[cfg(all(target_os = "macos", feature = "network"))]
pub(crate) mod network;
#[cfg(feature = "disk")]
pub(crate) mod objc;
#[cfg(all(target_os = "macos", feature = "hardware"))]
pub(crate) mod power;
#[cfg(all(
    target_os = "macos",
    feature = "system",
    not(feature = "apple-sandbox")
))]
pub(crate) mod process;
#[cfg(feature = "system")]
pub(crate) mod system;
#[cfg(all(target_os = "macos", feature = "user"))]
pub(crate) mod users;

#[cfg(any(
    feature = "system",
    all(
        target_os = "macos",
        feature = "component",
        not(feature = "apple-sandbox"),
        any(target_arch = "x86", target_arch = "x86_64")
    )
))]
#[cfg(feature = "system")]
pub(crate) use self::mach::mach_host_self;
#[cfg(feature = "disk")]
pub(crate) use self::objc::with_autorelease;
