use std::fmt;

use crate::support::impl_get_set::impl_get_set;

/// The supported kinds of disks.
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub enum DiskKind {
    /// An HDD.
    HDD,
    /// An SSD.
    SSD,
    /// An external disk, such as USB or SD.
    External,
    /// A network disk.
    Network,
    /// A virtual disk image, such as an ISO or an Apple Disk Image (.dmg).
    DiskImage,
    /// An unknown disk type.
    Unknown(isize),
}

impl fmt::Display for DiskKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match *self {
            DiskKind::HDD => "HDD",
            DiskKind::SSD => "SSD",
            DiskKind::External => "External",
            DiskKind::Network => "Network",
            DiskKind::DiskImage => "Disk Image",
            _ => "Unknown",
        })
    }
}

/// Selects which [`Disk`][crate::disk::Disk] fields to refresh.
#[derive(Clone, Copy, Debug)]
pub struct DiskRefreshKind {
    kind: bool,
    storage: bool,
    fast_storage: bool,
    io_usage: bool,
    network: bool,
}

impl Default for DiskRefreshKind {
    /// Creates a `DiskRefreshKind` with these defaults: - `kind`: `true`
    fn default() -> Self {
        Self {
            kind: true,
            storage: true,
            fast_storage: false,
            io_usage: true,
            network: false,
        }
    }
}

impl DiskRefreshKind {
    /// Creates a `DiskRefreshKind` with every option disabled.
    pub fn nothing() -> Self {
        Self {
            kind: false,
            storage: false,
            fast_storage: false,
            io_usage: false,
            network: false,
        }
    }

    /// Creates a `DiskRefreshKind` with every option enabled.
    pub fn everything() -> Self {
        Self {
            kind: true,
            storage: true,
            fast_storage: false,
            io_usage: true,
            network: true,
        }
    }

    impl_get_set!(DiskRefreshKind, kind, with_kind, without_kind);
    impl_get_set!(DiskRefreshKind, storage, with_storage, without_storage);
    impl_get_set!(DiskRefreshKind, io_usage, with_io_usage, without_io_usage);
    impl_get_set!(DiskRefreshKind, network, with_network, without_network);

    /// Returns whether the macOS fast storage path is enabled.
    pub fn fast_storage(&self) -> bool {
        self.fast_storage
    }

    /// Enables the macOS fast storage path.
    ///
    /// On macOS, `storage` then reads plain available capacity instead of the
    /// expensive important-usage capacity key. Ignored on other platforms and
    /// never enabled by `default()` or `everything()`.
    #[must_use]
    pub fn with_fast_storage(mut self) -> Self {
        self.fast_storage = true;
        self
    }

    /// Disables the macOS fast storage path.
    #[must_use]
    pub fn without_fast_storage(mut self) -> Self {
        self.fast_storage = false;
        self
    }
}
