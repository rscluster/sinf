//! Enumerates file handles owned by a process.

use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::Wdk::Foundation::{NtQueryObject, OBJECT_INFORMATION_CLASS};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};
use windows::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, STATUS_INFO_LENGTH_MISMATCH, STATUS_SUCCESS,
    UNICODE_STRING,
};
use windows::Win32::Storage::FileSystem::{FILE_NAME_NORMALIZED, GetFinalPathNameByHandleW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};

use crate::Pid;

use super::HandleWrapper;

const SYSTEM_EXTENDED_HANDLE_INFORMATION: i32 = 64;
const OBJECT_TYPE_INFORMATION: OBJECT_INFORMATION_CLASS = OBJECT_INFORMATION_CLASS(2);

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

    // The File object type index depends on the loaded kernel components, so
    // resolve it by object type name instead of hardcoding an index.
    let mut file_types = HashSet::new();
    for entry in &process_entries {
        if file_types.contains(&entry.object_type_index) {
            continue;
        }
        if let Some(duplicate) = duplicate_handle(source.raw(), current, entry.handle_value)
            && is_file_object(duplicate.raw())
        {
            file_types.insert(entry.object_type_index);
        }
    }

    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for entry in process_entries {
        if !file_types.contains(&entry.object_type_index) {
            continue;
        }
        let Some(duplicate) = duplicate_handle(source.raw(), current, entry.handle_value) else {
            continue;
        };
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

fn is_file_object(handle: HANDLE) -> bool {
    let mut buffer = vec![0u8; 1024];
    let mut length = 0u32;
    let status = unsafe {
        NtQueryObject(
            Some(handle),
            OBJECT_TYPE_INFORMATION,
            Some(buffer.as_mut_ptr().cast()),
            buffer.len() as u32,
            Some(&mut length),
        )
    };
    if status != STATUS_SUCCESS || (length as usize) < size_of::<UNICODE_STRING>() {
        return false;
    }
    let name = unsafe { std::ptr::read_unaligned(buffer.as_ptr() as *const UNICODE_STRING) };
    if name.Buffer.is_null() || name.Length == 0 {
        return false;
    }
    let len = name.Length as usize / 2;
    let name = unsafe { std::slice::from_raw_parts(name.Buffer.0, len) };
    let name = String::from_utf16_lossy(name);
    name.eq_ignore_ascii_case("File")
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

    let mut buffer = vec![0u64; (length as usize).div_ceil(8) + 16];
    for _ in 0..4 {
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
        buffer.resize((length as usize).div_ceil(8) + 16, 0);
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
