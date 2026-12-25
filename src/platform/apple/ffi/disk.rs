#[cfg(target_os = "macos")]
use std::ffi::CString;
use std::ffi::{CStr, OsStr, OsString};
use std::mem;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;

use libc::c_void;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL,
    kCFTypeArrayCallBacks, kCFURLVolumeAvailableCapacityForImportantUsageKey,
    kCFURLVolumeAvailableCapacityKey, kCFURLVolumeIsBrowsableKey, kCFURLVolumeIsEjectableKey,
    kCFURLVolumeIsInternalKey, kCFURLVolumeIsRemovableKey, kCFURLVolumeNameKey,
    kCFURLVolumeTotalCapacityKey,
};

/// Owns a retained `CFURL` for a mounted volume.
pub(crate) struct VolumeUrl(CFRetained<CFURL>);

impl VolumeUrl {
    pub(crate) fn from_mount_point(path: &Path) -> Option<Self> {
        CFURL::from_file_path(path).map(Self)
    }

    fn as_url(&self) -> &CFURL {
        &self.0
    }

    #[cfg(test)]
    pub(crate) fn for_test() -> Self {
        Self(CFURL::from_directory_path("/").expect("failed to create a test CFURL"))
    }
}

/// Low-level information extracted from a `statfs` entry.
pub(crate) struct DiskStat {
    pub(crate) mount_point: PathBuf,
    pub(crate) file_system: OsString,
    #[cfg(target_os = "macos")]
    pub(crate) bsd_name: Option<CString>,
    pub(crate) is_read_only: bool,
    pub(crate) is_local: bool,
}

/// CoreFoundation keys used to query volume properties.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum VolumeKey {
    Name,
    IsBrowsable,
    IsEjectable,
    IsRemovable,
    IsInternal,
    TotalCapacity,
    AvailableCapacityForImportantUsage,
    AvailableCapacity,
}

/// Properties that are always requested when listing volumes.
const BASE_KEYS: &[VolumeKey] = &[VolumeKey::Name, VolumeKey::IsBrowsable];
/// Properties used to determine whether a volume is removable.
const REMOVABILITY_KEYS: &[VolumeKey] = &[
    VolumeKey::IsEjectable,
    VolumeKey::IsRemovable,
    VolumeKey::IsInternal,
];
/// Properties used to refresh storage capacity.
const CAPACITY_KEYS: &[VolumeKey] = &[
    VolumeKey::TotalCapacity,
    VolumeKey::AvailableCapacityForImportantUsage,
    VolumeKey::AvailableCapacity,
];
/// Fast macOS capacity keys; skips the expensive important-usage query.
const FAST_CAPACITY_KEYS: &[VolumeKey] = &[
    VolumeKey::TotalCapacity,
    VolumeKey::AvailableCapacity,
];

/// Returns the CoreFoundation key for a volume property.
fn volume_key(key: VolumeKey) -> Option<&'static CFString> {
    // SAFETY: `kCFURLVolume*Key` are immutable `CFString` constants exported by
    // CoreFoundation; reading them is valid for the lifetime of the process.
    unsafe {
        match key {
            VolumeKey::Name => kCFURLVolumeNameKey,
            VolumeKey::IsBrowsable => kCFURLVolumeIsBrowsableKey,
            VolumeKey::IsEjectable => kCFURLVolumeIsEjectableKey,
            VolumeKey::IsRemovable => kCFURLVolumeIsRemovableKey,
            VolumeKey::IsInternal => kCFURLVolumeIsInternalKey,
            VolumeKey::TotalCapacity => kCFURLVolumeTotalCapacityKey,
            VolumeKey::AvailableCapacityForImportantUsage => {
                kCFURLVolumeAvailableCapacityForImportantUsageKey
            }
            VolumeKey::AvailableCapacity => kCFURLVolumeAvailableCapacityKey,
        }
    }
}

/// Capacity values extracted from a volume property dictionary.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VolumeCapacities {
    pub(crate) total: Option<u64>,
    pub(crate) available: Option<u64>,
}

/// Safe view over the property dictionary of a mounted volume.
pub(crate) struct VolumeProperties(CFRetained<CFDictionary>);

impl VolumeProperties {
    /// Fetches the properties needed to list volumes.
    pub(crate) fn fetch_list(volume: &VolumeUrl, storage: bool) -> Option<Self> {
        let mut keys = Vec::with_capacity(BASE_KEYS.len() + REMOVABILITY_KEYS.len() + 3);
        keys.extend_from_slice(BASE_KEYS);
        keys.extend_from_slice(REMOVABILITY_KEYS);
        if storage {
            keys.extend_from_slice(CAPACITY_KEYS);
        }
        Self::fetch(volume, &keys)
    }

    /// Fetches the properties needed to refresh storage capacity.
    pub(crate) fn fetch_capacities(volume: &VolumeUrl) -> Option<Self> {
        Self::fetch(volume, CAPACITY_KEYS)
    }

    /// Fetches total and plain available capacity for the fast path.
    pub(crate) fn fetch_fast_capacities(volume: &VolumeUrl) -> Option<Self> {
        Self::fetch(volume, FAST_CAPACITY_KEYS)
    }

    fn fetch(volume: &VolumeUrl, keys: &[VolumeKey]) -> Option<Self> {
        let keys: Vec<&CFString> = keys.iter().filter_map(|&key| volume_key(key)).collect();
        if keys.is_empty() {
            return None;
        }
        let requested = build_requested_properties(&keys)?;
        get_disk_properties(volume.as_url(), &requested).map(Self)
    }

    pub(crate) fn name(&self) -> Option<String> {
        get_str_value(&self.0, volume_key(VolumeKey::Name))
    }

    pub(crate) fn total_capacity(&self) -> Option<u64> {
        get_int_value(&self.0, volume_key(VolumeKey::TotalCapacity))
    }

    pub(crate) fn capacities(&self) -> VolumeCapacities {
        VolumeCapacities {
            total: self.total_capacity(),
            available: self.available_capacity(),
        }
    }

    /// Returns the best available free-space estimate.
    ///
    /// `AvailableCapacityForImportantUsage` is preferred over `AvailableCapacity`
    /// because it accounts for more of the system's properties, such as the trash
    /// and system-managed caches.
    pub(crate) fn available_capacity(&self) -> Option<u64> {
        get_int_value(
            &self.0,
            volume_key(VolumeKey::AvailableCapacityForImportantUsage),
        )
        .filter(|bytes| *bytes != 0)
        .or_else(|| get_int_value(&self.0, volume_key(VolumeKey::AvailableCapacity)))
    }

    pub(crate) fn is_browsable(&self) -> Option<bool> {
        get_bool_value(&self.0, volume_key(VolumeKey::IsBrowsable))
    }

    pub(crate) fn is_ejectable(&self) -> Option<bool> {
        get_bool_value(&self.0, volume_key(VolumeKey::IsEjectable))
    }

    pub(crate) fn is_removable(&self) -> Option<bool> {
        get_bool_value(&self.0, volume_key(VolumeKey::IsRemovable))
    }

    pub(crate) fn is_internal(&self) -> Option<bool> {
        get_bool_value(&self.0, volume_key(VolumeKey::IsInternal))
    }
}

#[allow(clippy::uninit_vec)]
pub(crate) fn stat_list() -> Vec<DiskStat> {
    let count = unsafe { libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if count < 1 {
        return Vec::new();
    }

    let Some(bufsize) = (count as usize).checked_mul(mem::size_of::<libc::statfs>()) else {
        return Vec::new();
    };
    let Ok(bufsize) = libc::c_int::try_from(bufsize) else {
        return Vec::new();
    };

    let mut disks: Vec<libc::statfs> = Vec::with_capacity(count as usize);
    let count = unsafe { libc::getfsstat(disks.as_mut_ptr(), bufsize, libc::MNT_NOWAIT) };

    if count < 1 || count as usize > disks.capacity() {
        return Vec::new();
    }

    unsafe { disks.set_len(count as usize) };
    disks.iter().map(stat_to_disk_stat).collect()
}

fn stat_to_disk_stat(stat: &libc::statfs) -> DiskStat {
    let mount_point = mount_point(stat);

    let file_system = {
        let len = stat
            .f_fstypename
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(stat.f_fstypename.len());
        OsString::from_vec(stat.f_fstypename[..len].iter().map(|c| *c as u8).collect())
    };

    #[cfg(target_os = "macos")]
    let bsd_name = bsd_name(stat);

    DiskStat {
        mount_point,
        file_system,
        #[cfg(target_os = "macos")]
        bsd_name,
        is_read_only: (stat.f_flags & libc::MNT_RDONLY as u32) != 0,
        is_local: (stat.f_flags & libc::MNT_LOCAL as u32) != 0,
    }
}

fn mount_point(stat: &libc::statfs) -> PathBuf {
    let bytes = unsafe { CStr::from_ptr(stat.f_mntonname.as_ptr()) }.to_bytes();
    PathBuf::from(OsStr::from_bytes(bytes))
}

#[cfg(target_os = "macos")]
fn bsd_name(stat: &libc::statfs) -> Option<CString> {
    // Remove the `/dev/` prefix from the value.
    let bytes = unsafe { CStr::from_ptr(stat.f_mntfromname.as_ptr()) }.to_bytes();
    let name = bytes.strip_prefix(b"/dev/").or_else(|| {
        sinf_debug!("unknown disk mount path format");
        None
    })?;
    CString::new(name).ok().or_else(|| {
        sinf_debug!("disk device name contains a NUL byte");
        None
    })
}

fn build_requested_properties(properties: &[&CFString]) -> Option<CFRetained<CFArray>> {
    unsafe {
        CFArray::new(
            None,
            properties.as_ptr() as *mut *const c_void,
            properties.len() as _,
            &kCFTypeArrayCallBacks,
        )
    }
}

fn get_disk_properties(
    volume_url: &CFURL,
    requested_properties: &CFArray,
) -> Option<CFRetained<CFDictionary>> {
    unsafe { volume_url.resource_properties_for_keys(Some(requested_properties), ptr::null_mut()) }
}

pub(crate) fn get_str_value(dict: &CFDictionary, key: Option<&CFString>) -> Option<String> {
    unsafe {
        get_dict_value(dict, key, |value| {
            let value = &*value.cast::<CFType>();
            value.downcast_ref::<CFString>().map(ToString::to_string)
        })
    }
}

pub(crate) fn get_bool_value(dict: &CFDictionary, key: Option<&CFString>) -> Option<bool> {
    unsafe {
        get_dict_value(dict, key, |value| {
            let value = &*value.cast::<CFType>();
            value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
        })
    }
}

pub(crate) fn get_int_value(dict: &CFDictionary, key: Option<&CFString>) -> Option<u64> {
    unsafe {
        get_dict_value(dict, key, |value| {
            let value = &*value.cast::<CFType>();
            let value = value.downcast_ref::<CFNumber>()?;
            u64::try_from(value.as_i64()?).ok()
        })
    }
}

unsafe fn get_dict_value<T, F: FnOnce(*const c_void) -> Option<T>>(
    dict: &CFDictionary,
    key: Option<&CFString>,
    callback: F,
) -> Option<T> {
    let key = key?;
    let mut value = ptr::null();
    // SAFETY: `dict` is a valid `CFDictionary` and `key` is a valid `CFString`.
    if unsafe { dict.value_if_present(key as *const CFString as *const c_void, &mut value) } {
        callback(value)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KEYS: [VolumeKey; 8] = [
        VolumeKey::Name,
        VolumeKey::IsBrowsable,
        VolumeKey::IsEjectable,
        VolumeKey::IsRemovable,
        VolumeKey::IsInternal,
        VolumeKey::TotalCapacity,
        VolumeKey::AvailableCapacityForImportantUsage,
        VolumeKey::AvailableCapacity,
    ];

    #[test]
    fn volume_keys_are_available() {
        for key in ALL_KEYS {
            assert!(volume_key(key).is_some(), "missing CFString for {key:?}");
        }
    }

    #[test]
    fn requested_properties_are_built() {
        let keys: Vec<_> = ALL_KEYS.iter().filter_map(|&key| volume_key(key)).collect();
        assert_eq!(keys.len(), ALL_KEYS.len());
        assert!(build_requested_properties(&keys).is_some());
    }
}

#[cfg(all(test, target_os = "macos"))]
mod macos_tests {
    use super::*;

    #[test]
    fn bsd_name_is_nul_terminated() {
        let mut stat = unsafe { mem::zeroed::<libc::statfs>() };
        for (dst, src) in stat
            .f_mntfromname
            .iter_mut()
            .zip(b"/dev/disk3s1".iter().copied())
        {
            *dst = src as libc::c_char;
        }

        let name = bsd_name(&stat).expect("bsd name");
        assert_eq!(name.as_bytes(), b"disk3s1");
        assert_eq!(name.as_bytes_with_nul().last(), Some(&0));
    }
}
