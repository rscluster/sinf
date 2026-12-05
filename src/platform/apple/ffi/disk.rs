use std::ffi::{CStr, OsStr, OsString};
use std::mem;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use libc::c_void;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFURL, kCFTypeArrayCallBacks,
    kCFURLVolumeAvailableCapacityForImportantUsageKey, kCFURLVolumeAvailableCapacityKey,
};

/// Owns a retained `CFURL` for a mounted volume.
pub(crate) struct VolumeUrl(CFRetained<CFURL>);

// SAFETY: `CFURL` objects are immutable after creation and only accessed through `&self`.
unsafe impl Send for VolumeUrl {}

impl VolumeUrl {
    pub(crate) fn from_mount_point(path: &Path) -> Option<Self> {
        CFURL::from_file_path(path).map(Self)
    }

    pub(crate) fn as_url(&self) -> &CFURL {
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
    pub(crate) bsd_name: Option<Vec<u8>>,
    pub(crate) is_read_only: bool,
}

#[allow(clippy::uninit_vec)]
pub(crate) fn stat_list() -> Vec<DiskStat> {
    let raw_disks = unsafe {
        let count = libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT);
        if count < 1 {
            return Vec::new();
        }
        let bufsize = count * mem::size_of::<libc::statfs>() as libc::c_int;
        let mut disks: Vec<libc::statfs> = Vec::with_capacity(count as usize);
        let count = libc::getfsstat(disks.as_mut_ptr(), bufsize, libc::MNT_NOWAIT);

        if count < 1 {
            return Vec::new();
        }

        disks.set_len(count as usize);
        disks
    };

    raw_disks.iter().map(stat_to_disk_stat).collect()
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
    }
}

fn mount_point(stat: &libc::statfs) -> PathBuf {
    let bytes = unsafe { CStr::from_ptr(stat.f_mntonname.as_ptr()) }.to_bytes();
    PathBuf::from(OsStr::from_bytes(bytes))
}

#[cfg(target_os = "macos")]
fn bsd_name(stat: &libc::statfs) -> Option<Vec<u8>> {
    // Remove the `/dev/` prefix from the value.
    let bytes = unsafe { CStr::from_ptr(stat.f_mntfromname.as_ptr()) }.to_bytes();
    bytes
        .strip_prefix(b"/dev/")
        .map(|slice| slice.to_vec())
        .or_else(|| {
            sinf_debug!("unknown disk mount path format");
            None
        })
}

pub(crate) fn build_requested_properties(
    properties: &[Option<&CFString>],
) -> Option<CFRetained<CFArray>> {
    unsafe {
        CFArray::new(
            None,
            properties.as_ptr() as *mut *const c_void,
            properties.len() as _,
            &kCFTypeArrayCallBacks,
        )
    }
}

pub(crate) fn get_disk_properties(
    volume_url: &CFURL,
    requested_properties: &CFArray,
) -> Option<CFRetained<CFDictionary>> {
    unsafe { volume_url.resource_properties_for_keys(Some(requested_properties), ptr::null_mut()) }
}

pub(crate) fn get_str_value(dict: &CFDictionary, key: Option<&CFString>) -> Option<String> {
    unsafe {
        get_dict_value(dict, key, |v| {
            let v = &*v.cast::<CFString>();
            Some(v.to_string())
        })
    }
}

pub(crate) fn get_bool_value(dict: &CFDictionary, key: Option<&CFString>) -> Option<bool> {
    unsafe {
        get_dict_value(dict, key, |v| {
            let v = &*v.cast::<CFBoolean>();
            Some(v.as_bool())
        })
    }
}

pub(crate) fn get_int_value(dict: &CFDictionary, key: Option<&CFString>) -> Option<u64> {
    unsafe {
        get_dict_value(dict, key, |v| {
            let v = &*v.cast::<CFNumber>();
            Some(v.as_i64()? as u64)
        })
    }
}

unsafe fn get_dict_value<T, F: FnOnce(*const c_void) -> Option<T>>(
    dict: &CFDictionary,
    key: Option<&CFString>,
    callback: F,
) -> Option<T> {
    let mut value = ptr::null();
    let key: *const CFString = key.map(|key| key as *const CFString).unwrap_or(ptr::null());
    if unsafe { dict.value_if_present(key.cast(), &mut value) } {
        callback(value)
    } else {
        None
    }
}
