use std::ops::Deref;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
#[cfg(feature = "disk")]
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ACCESS_RIGHTS, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING,
};

/// Owns a raw Windows handle and closes it on drop.
pub(crate) struct HandleWrapper(HANDLE);

impl HandleWrapper {
    #[cfg(any(feature = "system", feature = "disk", feature = "hardware"))]
    pub(crate) fn new(handle: HANDLE) -> Option<Self> {
        if handle.is_invalid() {
            None
        } else {
            Some(Self(handle))
        }
    }

    #[cfg(feature = "disk")]
    pub(crate) fn new_from_file(
        drive_name: &[u16],
        open_rights: FILE_ACCESS_RIGHTS,
        share_mode: FILE_SHARE_MODE,
        flags_and_attributes: FILE_FLAGS_AND_ATTRIBUTES,
    ) -> Option<Self> {
        let lpfilename = windows::core::PCWSTR::from_raw(drive_name.as_ptr());
        let handle = unsafe {
            CreateFileW(
                lpfilename,
                open_rights.0,
                share_mode,
                None,
                OPEN_EXISTING,
                flags_and_attributes,
                Some(HANDLE::default()),
            )
        }
        .ok()?;
        if handle.is_invalid() {
            sinf_debug!(
                "Expected handle to {:?} to be valid",
                String::from_utf16_lossy(drive_name)
            );
            None
        } else {
            Some(Self(handle))
        }
    }

    pub(crate) fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Deref for HandleWrapper {
    type Target = HANDLE;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for HandleWrapper {
    fn drop(&mut self) {
        let _err = unsafe { CloseHandle(self.0) };
    }
}

#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl Send for HandleWrapper {}
unsafe impl Sync for HandleWrapper {}
