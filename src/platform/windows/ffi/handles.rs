//! Enumerates file handles owned by a process.

use std::collections::HashSet;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};
use windows::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, STATUS_INFO_LENGTH_MISMATCH, STATUS_SUCCESS,
};
use windows::Win32::Storage::FileSystem::{
    FILE_NAME_NORMALIZED, FILE_TYPE_DISK, GetFileType, GetFinalPathNameByHandleW,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};

use crate::Pid;

use super::HandleWrapper;

const SYSTEM_EXTENDED_HANDLE_INFORMATION: i32 = 64;

#[repr(C)]
struct SystemHandleTableEntryInfoEx {
    object: *mut c_void,
    unique_process_id: usize,
    handle_value: usize,
    granted_access: u32,
    creator_back_trace_index: u16,
    object_type_index: u16,
    handle_attributes: u32,
    reserved: u32,
}

#[repr(C)]
struct SystemHandleInformationEx {
    number_of_handles: usize,
    reserved: usize,
    handles: [SystemHandleTableEntryInfoEx; 1],
}

pub(crate) fn open_files(pid: Pid) -> Option<Vec<PathBuf>> {
    let table = query_handles()?;
    let source = unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, pid.0 as u32) }.ok()?;
    let source = HandleWrapper::new(source)?;
    let current = unsafe { GetCurrentProcess() };

    let table_ptr = table.as_ptr() as *const SystemHandleInformationEx;
    let info = unsafe { &*table_ptr };
    let entries = info.handles.as_ptr();
    let process_entries = (0..info.number_of_handles)
        .map(|index| unsafe { &*entries.add(index) })
        .filter(|entry| entry.unique_process_id == pid.0)
        .collect::<Vec<_>>();

    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for entry in process_entries {
        let Some(duplicate) = duplicate_handle(source.raw(), current, entry.handle_value) else {
            continue;
        };
        if unsafe { GetFileType(duplicate.raw()) } != FILE_TYPE_DISK {
            continue;
        }
        if let Some(path) = final_path(duplicate.raw())
            && seen.insert(path.clone())
        {
            paths.push(path);
        }
    }
    Some(paths)
}

fn duplicate_handle(source: HANDLE, current: HANDLE, handle_value: usize) -> Option<HandleWrapper> {
    let mut duplicate = HANDLE::default();
    unsafe {
        DuplicateHandle(
            source,
            HANDLE(handle_value as *mut c_void),
            current,
            &mut duplicate,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        )
    }
    .ok()?;
    HandleWrapper::new(duplicate)
}

fn query_handles() -> Option<Vec<u64>> {
    let mut length = 0u32;
    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_INFORMATION_CLASS(SYSTEM_EXTENDED_HANDLE_INFORMATION),
            null_mut(),
            0,
            &mut length,
        )
    };
    if status != STATUS_INFO_LENGTH_MISMATCH || length == 0 {
        return None;
    }

    // Leave generous headroom because the system-wide handle table can grow
    // between the sizing call and the actual query.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8) + 1024];
    for _ in 0..8 {
        let status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_INFORMATION_CLASS(SYSTEM_EXTENDED_HANDLE_INFORMATION),
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut length,
            )
        };
        if status == STATUS_SUCCESS {
            return Some(buffer);
        }
        if status != STATUS_INFO_LENGTH_MISMATCH || length == 0 {
            return None;
        }
        buffer.resize((length as usize).div_ceil(8) + 1024, 0);
    }
    None
}

fn final_path(handle: HANDLE) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 1024];
    for _ in 0..2 {
        let len = unsafe { GetFinalPathNameByHandleW(handle, &mut buffer, FILE_NAME_NORMALIZED) };
        if len == 0 {
            return None;
        }
        let len = len as usize;
        if len <= buffer.len() {
            let path = String::from_utf16_lossy(&buffer[..len]);
            return Some(PathBuf::from(normalize_path(path)));
        }
        buffer.resize(len, 0);
    }
    None
}

fn normalize_path(path: String) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_path;

    #[test]
    fn normalizes_verbatim_paths() {
        assert_eq!(normalize_path(r"\\?\C:\Windows".to_owned()), r"C:\Windows");
        assert_eq!(
            normalize_path(r"\\?\UNC\server\share".to_owned()),
            r"\\server\share"
        );
    }
}
