use std::ffi::{OsString, c_void};
use std::mem::{MaybeUninit, size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::ptr::null_mut;
use std::sync::OnceLock;

use ntapi::ntrtl::RTL_USER_PROCESS_PARAMETERS;
use ntapi::ntwow64::{PEB32, RTL_USER_PROCESS_PARAMETERS32};
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Wdk::System::Threading::{
    NtQueryInformationProcess, PROCESSINFOCLASS, ProcessBasicInformation,
    ProcessCommandLineInformation, ProcessWow64Information,
};
use windows::Win32::Foundation::{
    ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE, HLOCAL, HMODULE, LocalFree, MAX_PATH,
    STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL, STATUS_INFO_LENGTH_MISMATCH, STILL_ACTIVE,
    UNICODE_STRING, WAIT_OBJECT_0,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, PSID, TOKEN_GROUPS,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER, TokenGroups, TokenIntegrityLevel, TokenUser,
};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::Memory::{
    GetProcessHeap, HEAP_ZERO_MEMORY, HeapAlloc, HeapFree, MEMORY_BASIC_INFORMATION, VirtualQueryEx,
};
use windows::Win32::System::ProcessStatus::{
    GetModuleFileNameExW, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::OSVERSIONINFOEXW;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetPriorityClass, GetProcessAffinityMask, GetProcessHandleCount,
    GetProcessIoCounters, GetProcessTimes, GetSystemTimes, INFINITE, IO_COUNTERS, OpenProcess,
    OpenProcessToken, PEB, PROCESS_BASIC_INFORMATION, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, PROCESS_VM_READ,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::CommandLineToArgvW;
use windows::core::{Owned, PCWSTR};

use crate::Pid;

use super::HandleWrapper;
use super::sid as sid_ffi;

pub(crate) struct ProcessEntry {
    pub(crate) pid: u32,
    pub(crate) parent_pid: u32,
    pub(crate) threads: u32,
    pub(crate) exe_name: String,
}

pub(crate) struct ProcessTimes {
    pub(crate) creation: u64,
    pub(crate) kernel: u64,
    pub(crate) user: u64,
}

pub(crate) struct SystemTimes {
    pub(crate) kernel: u64,
    pub(crate) user: u64,
}

#[inline(always)]
fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub(crate) fn open_process_handler(pid: Pid) -> Option<HandleWrapper> {
    if pid.0 == 0 {
        return None;
    }
    let options = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ;

    HandleWrapper::new(unsafe { OpenProcess(options, false, pid.0 as u32).unwrap_or_default() })
        .or_else(|| {
            sinf_debug!(
                "OpenProcess failed, error: {:?}",
                std::io::Error::last_os_error()
            );
            HandleWrapper::new(unsafe {
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid.0 as u32)
                    .unwrap_or_default()
            })
        })
        .or_else(|| {
            sinf_debug!(
                "OpenProcess limited failed, error: {:?}",
                std::io::Error::last_os_error()
            );
            None
        })
}

pub(crate) fn open_process_synchronize(pid: Pid) -> Option<HandleWrapper> {
    HandleWrapper::new(unsafe {
        OpenProcess(PROCESS_SYNCHRONIZE, false, pid.0 as u32).unwrap_or_default()
    })
}

pub(crate) fn wait_for_process(handle: &HandleWrapper) -> bool {
    let result = unsafe { WaitForSingleObject(handle.raw(), INFINITE) };
    if result != WAIT_OBJECT_0 {
        sinf_debug!(
            "`WaitForSingleObject` failed: {:?}",
            std::io::Error::last_os_error()
        );
        false
    } else {
        true
    }
}

pub(crate) fn is_process_running(handle: &HandleWrapper) -> bool {
    let mut exit_code = 0;
    unsafe { GetExitCodeProcess(handle.raw(), &mut exit_code) }.is_ok()
        && exit_code == STILL_ACTIVE.0 as u32
}

pub(crate) fn exit_code(handle: &HandleWrapper) -> Option<u32> {
    let mut exit_status = 0;
    unsafe { GetExitCodeProcess(handle.raw(), &mut exit_status) }
        .ok()
        .map(|_| exit_status)
}

pub(crate) fn handle_count(handle: &HandleWrapper) -> Option<u32> {
    let mut handles_count = 0;
    unsafe { GetProcessHandleCount(handle.raw(), &mut handles_count) }
        .ok()
        .map(|_| handles_count)
}

pub(crate) fn process_session_id(pid: Pid) -> Option<u32> {
    let mut out = 0;
    if unsafe { ProcessIdToSessionId(pid.as_u32(), &mut out) }.is_ok() {
        return Some(out);
    }
    sinf_debug!(
        "ProcessIdToSessionId failed, error: {:?}",
        std::io::Error::last_os_error()
    );
    None
}

pub(crate) fn terminate_process(pid: Pid) -> Option<bool> {
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid.0 as u32) }.ok()?;
    let handle = HandleWrapper::new(handle)?;
    unsafe { TerminateProcess(handle.raw(), 1) }.ok()?;
    Some(true)
}

pub(crate) fn process_memory_info(handle: &HandleWrapper) -> Option<(u64, u64)> {
    let mut mem_info = PROCESS_MEMORY_COUNTERS_EX::default();
    unsafe {
        GetProcessMemoryInfo(
            handle.raw(),
            &mut mem_info as *mut _ as *mut _,
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as _,
        )
    }
    .ok()?;
    Some((mem_info.WorkingSetSize as u64, mem_info.PrivateUsage as u64))
}

pub(crate) fn process_io_counters(handle: &HandleWrapper) -> Option<(u64, u64)> {
    let mut counters = MaybeUninit::<IO_COUNTERS>::uninit();
    unsafe { GetProcessIoCounters(handle.raw(), counters.as_mut_ptr()) }.ok()?;
    let counters = unsafe { counters.assume_init() };
    Some((counters.ReadTransferCount, counters.WriteTransferCount))
}

pub(crate) fn process_priority(handle: &HandleWrapper) -> Option<u32> {
    let priority = unsafe { GetPriorityClass(handle.raw()) };
    (priority != 0).then_some(priority)
}

pub(crate) fn process_affinity(handle: &HandleWrapper) -> Option<(usize, usize)> {
    let mut process_mask = 0usize;
    let mut system_mask = 0usize;
    unsafe { GetProcessAffinityMask(handle.raw(), &mut process_mask, &mut system_mask) }.ok()?;
    Some((process_mask, system_mask))
}

pub(crate) fn process_integrity_level(handle: &HandleWrapper) -> Option<String> {
    let mut token = Default::default();
    if unsafe { OpenProcessToken(handle.raw(), TOKEN_QUERY, &mut token) }.is_err() {
        return None;
    }
    let token = HandleWrapper::new(token)?;

    let mut size = 0u32;
    let _ = unsafe { GetTokenInformation(token.raw(), TokenIntegrityLevel, None, 0, &mut size) };
    if size == 0 {
        return None;
    }

    // `TOKEN_MANDATORY_LABEL` contains pointers, so keep the buffer aligned.
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    if unsafe {
        GetTokenInformation(
            token.raw(),
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &mut size,
        )
    }
    .is_err()
    {
        return None;
    }

    let label = unsafe { &*(buffer.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
    let sid: PSID = label.Label.Sid;
    if sid.is_invalid() {
        return None;
    }
    let count = unsafe { *GetSidSubAuthorityCount(sid) } as u32;
    if count == 0 {
        return None;
    }
    let rid = unsafe { *GetSidSubAuthority(sid, count - 1) };
    Some(
        match rid {
            0x0000 => "Untrusted",
            0x1000 => "Low",
            0x2000 => "Medium",
            0x2100 => "Medium Plus",
            0x3000 => "High",
            0x4000 => "System",
            0x5000 => "Protected Process",
            _ => return Some(format!("0x{rid:04x}")),
        }
        .to_owned(),
    )
}

pub(crate) fn process_times(handle: &HandleWrapper) -> Option<ProcessTimes> {
    let mut creation: FILETIME = unsafe { zeroed() };
    let mut exit: FILETIME = unsafe { zeroed() };
    let mut kernel: FILETIME = unsafe { zeroed() };
    let mut user: FILETIME = unsafe { zeroed() };

    unsafe {
        GetProcessTimes(
            handle.raw(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    }
    .ok()?;

    Some(ProcessTimes {
        creation: filetime_to_u64(creation),
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

pub(crate) fn system_times() -> Option<SystemTimes> {
    let mut idle: FILETIME = unsafe { zeroed() };
    let mut kernel: FILETIME = unsafe { zeroed() };
    let mut user: FILETIME = unsafe { zeroed() };

    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;

    let _ = idle;
    Some(SystemTimes {
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

struct HeapWrap<T>(*mut T);

impl<T> HeapWrap<T> {
    unsafe fn new(size: u32) -> Option<Self> {
        unsafe {
            let ptr = HeapAlloc(GetProcessHeap().ok()?, HEAP_ZERO_MEMORY, size as _) as *mut T;
            if ptr.is_null() {
                sinf_debug!("HeapAlloc failed");
                None
            } else {
                Some(Self(ptr))
            }
        }
    }
}

impl<T> Drop for HeapWrap<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                if let Ok(heap) = GetProcessHeap() {
                    let _err = HeapFree(heap, Default::default(), Some(self.0.cast()));
                }
            }
        }
    }
}

pub(crate) fn process_user_sid(handle: &HandleWrapper) -> Option<Vec<u8>> {
    let token = open_process_token(handle)?;
    let mut size = 0;

    unsafe {
        if let Err(err) = GetTokenInformation(token.raw(), TokenUser, None, 0, &mut size)
            && err.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        {
            sinf_debug!("GetTokenInformation failed, error: {:?}", err);
            return None;
        }

        let ptu: HeapWrap<TOKEN_USER> = HeapWrap::new(size)?;

        if let Err(_err) =
            GetTokenInformation(token.raw(), TokenUser, Some(ptu.0.cast()), size, &mut size)
        {
            sinf_debug!(
                "GetTokenInformation failed (returned {_err:?}), error: {:?}",
                std::io::Error::last_os_error()
            );
            return None;
        }

        sid_ffi::copy_sid((*ptu.0).User.Sid)
    }
}

fn open_process_token(handle: &HandleWrapper) -> Option<HandleWrapper> {
    let mut token = Default::default();

    unsafe {
        if OpenProcessToken(handle.raw(), TOKEN_QUERY, &mut token).is_err() {
            sinf_debug!("OpenProcessToken failed");
            return None;
        }
    }

    HandleWrapper::new(token)
}

pub(crate) fn process_token_groups(handle: &HandleWrapper) -> Option<Vec<Vec<u8>>> {
    let token = open_process_token(handle)?;
    let mut size = 0u32;

    unsafe {
        if let Err(err) = GetTokenInformation(token.raw(), TokenGroups, None, 0, &mut size)
            && err.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        {
            sinf_debug!("GetTokenInformation(TokenGroups) failed: {err:?}");
            return None;
        }
        if size == 0 {
            return None;
        }

        // `TOKEN_GROUPS` contains pointers, so keep the buffer aligned.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        if GetTokenInformation(
            token.raw(),
            TokenGroups,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &mut size,
        )
        .is_err()
        {
            sinf_debug!(
                "GetTokenInformation(TokenGroups) failed: {:?}",
                std::io::Error::last_os_error()
            );
            return None;
        }

        let groups = &*(buffer.as_ptr() as *const TOKEN_GROUPS);
        let entries = groups.Groups.as_ptr();
        let mut sids = Vec::with_capacity(groups.GroupCount as usize);
        for index in 0..groups.GroupCount as usize {
            let entry = &*entries.add(index);
            // Skip deny-only groups (`SE_GROUP_USE_FOR_DENY_ONLY` = 0x10).
            if entry.Attributes & 0x10 != 0 {
                continue;
            }
            if let Some(sid) = sid_ffi::copy_sid(entry.Sid) {
                sids.push(sid);
            }
        }
        Some(sids)
    }
}

pub(crate) fn thread_ids(pid: Pid) -> Option<Vec<u32>> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0).ok()?;
        let snapshot = Owned::new(snapshot);
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut tasks = Vec::new();
        if Thread32First(*snapshot, &mut entry).is_ok() {
            loop {
                if entry.th32OwnerProcessID == pid.as_u32() {
                    tasks.push(entry.th32ThreadID);
                }
                if Thread32Next(*snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        Some(tasks)
    }
}

pub(crate) fn process_entries() -> Option<Vec<ProcessEntry>> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?;
    let snapshot = unsafe { Owned::new(snapshot) };

    let mut process_entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    unsafe {
        if Process32FirstW(*snapshot, &mut process_entry).is_err() {
            sinf_debug!("Process32FirstW has failed");
            return Some(Vec::new());
        }
    }

    let mut entries = Vec::new();
    loop {
        let name_end = process_entry
            .szExeFile
            .iter()
            .position(|&value| value == 0)
            .unwrap_or(process_entry.szExeFile.len());

        entries.push(ProcessEntry {
            pid: process_entry.th32ProcessID,
            parent_pid: process_entry.th32ParentProcessID,
            threads: process_entry.cntThreads,
            exe_name: String::from_utf16_lossy(&process_entry.szExeFile[..name_end]),
        });

        if unsafe { Process32NextW(*snapshot, &mut process_entry).is_err() } {
            break;
        }
    }

    Some(entries)
}

pub(crate) fn module_file_name(handle: &HandleWrapper) -> Option<Vec<u16>> {
    let mut exe_buf = [0u16; MAX_PATH as usize + 1];
    unsafe {
        GetModuleFileNameExW(
            Some(handle.raw()),
            Some(HMODULE::default()),
            exe_buf.as_mut_slice(),
        );
    }

    Some(exe_buf.to_vec())
}

fn windows_8_1_or_newer() -> &'static bool {
    static WINDOWS_8_1_OR_NEWER: OnceLock<bool> = OnceLock::new();
    WINDOWS_8_1_OR_NEWER.get_or_init(|| unsafe {
        let mut version_info: OSVERSIONINFOEXW = MaybeUninit::zeroed().assume_init();

        version_info.dwOSVersionInfoSize = size_of::<OSVERSIONINFOEXW>() as u32;
        if RtlGetVersion((&mut version_info as *mut OSVERSIONINFOEXW).cast()).is_err() {
            return true;
        }

        // Windows 8.1 reports version 6.3.
        version_info.dwMajorVersion > 6
            || version_info.dwMajorVersion == 6 && version_info.dwMinorVersion >= 3
    })
}

#[inline]
unsafe fn ph_query_process_variable_size(
    process_handle: HANDLE,
    process_information_class: PROCESSINFOCLASS,
) -> Option<Vec<u16>> {
    let mut return_length = MaybeUninit::<u32>::uninit();

    unsafe {
        if let Err(err) = NtQueryInformationProcess(
            process_handle,
            process_information_class as _,
            null_mut(),
            0,
            return_length.as_mut_ptr() as *mut _,
        )
        .ok()
            && ![
                STATUS_BUFFER_OVERFLOW.into(),
                STATUS_BUFFER_TOO_SMALL.into(),
                STATUS_INFO_LENGTH_MISMATCH.into(),
            ]
            .contains(&err.code())
        {
            return None;
        }

        let mut return_length = return_length.assume_init();
        let buf_len = (return_length as usize) / 2;
        let mut buffer: Vec<u16> = Vec::with_capacity(buf_len + 1);
        if NtQueryInformationProcess(
            process_handle,
            process_information_class as _,
            buffer.as_mut_ptr() as *mut _,
            return_length,
            &mut return_length as *mut _,
        )
        .is_err()
        {
            return None;
        }
        buffer.set_len(buf_len);
        buffer.push(0);
        Some(buffer)
    }
}

fn get_cmd_line_new(handle: HANDLE) -> Option<Vec<u16>> {
    unsafe {
        let buffer = ph_query_process_variable_size(handle, ProcessCommandLineInformation)?;
        // The returned UNICODE_STRING is not guaranteed to be NUL-terminated.
        // The real length is in `Length` (bytes); using `as_wide()` can read
        // trailing uninitialized bytes and corrupt the last argument.
        let unicode = std::ptr::read_unaligned(buffer.as_ptr() as *const UNICODE_STRING);
        if unicode.Buffer.is_null() || unicode.Length == 0 {
            return None;
        }

        let len = unicode.Length as usize / 2;
        let command_line = std::slice::from_raw_parts(unicode.Buffer.0 as *const u16, len).to_vec();
        let mut command_line = command_line;
        command_line.push(0);
        Some(command_line)
    }
}

pub(crate) fn command_line_args(buffer: &[u16]) -> Vec<OsString> {
    let mut argc = MaybeUninit::<i32>::uninit();
    unsafe {
        let buffer = PCWSTR::from_raw(buffer.as_ptr());
        let argv_p = CommandLineToArgvW(buffer, argc.as_mut_ptr());
        if argv_p.is_null() {
            return Vec::new();
        }
        let argc = argc.assume_init();
        let argv = std::slice::from_raw_parts(argv_p, argc as usize);

        let mut result = Vec::new();
        for arg in argv {
            result.push(OsString::from_wide(arg.as_wide()));
        }

        let _err = LocalFree(Some(HLOCAL(argv_p as _)));

        result
    }
}

unsafe fn get_region_size(handle: HANDLE, ptr: *const c_void) -> Result<usize, &'static str> {
    let mut meminfo = MaybeUninit::<MEMORY_BASIC_INFORMATION>::uninit();
    unsafe {
        if VirtualQueryEx(
            handle,
            Some(ptr),
            meminfo.as_mut_ptr().cast(),
            size_of::<MEMORY_BASIC_INFORMATION>(),
        ) == 0
        {
            return Err("Unable to read process memory information");
        }
        let meminfo = meminfo.assume_init();
        Ok((meminfo.RegionSize as isize - ptr.offset_from(meminfo.BaseAddress)) as usize)
    }
}

unsafe fn get_process_data(
    handle: HANDLE,
    ptr: *const c_void,
    size: usize,
) -> Result<Vec<u16>, &'static str> {
    let mut buffer: Vec<u16> = Vec::with_capacity(size / 2 + 1);
    let mut bytes_read = 0;

    unsafe {
        if ReadProcessMemory(
            handle,
            ptr,
            buffer.as_mut_ptr().cast(),
            size,
            Some(&mut bytes_read),
        )
        .is_err()
        {
            return Err("Unable to read process data");
        }

        if bytes_read != size {
            return Err("ReadProcessMemory returned unexpected number of bytes read");
        }

        buffer.set_len(size / 2);
        buffer.push(0);
    }

    Ok(buffer)
}

trait RtlUserProcessParameters {
    fn get_cmdline(&self, handle: HANDLE) -> Result<Vec<u16>, &'static str>;
    fn get_cwd(&self, handle: HANDLE) -> Result<Vec<u16>, &'static str>;
    fn get_environ(&self, handle: HANDLE) -> Result<Vec<u16>, &'static str>;
}

macro_rules! impl_RtlUserProcessParameters {
    ($t:ty) => {
        impl RtlUserProcessParameters for $t {
            fn get_cmdline(&self, handle: HANDLE) -> Result<Vec<u16>, &'static str> {
                let ptr = self.CommandLine.Buffer;
                let size = self.CommandLine.Length;
                unsafe { get_process_data(handle, ptr as _, size as _) }
            }
            fn get_cwd(&self, handle: HANDLE) -> Result<Vec<u16>, &'static str> {
                let ptr = self.CurrentDirectory.DosPath.Buffer;
                let size = self.CurrentDirectory.DosPath.Length;
                unsafe { get_process_data(handle, ptr as _, size as _) }
            }
            fn get_environ(&self, handle: HANDLE) -> Result<Vec<u16>, &'static str> {
                let ptr = self.Environment;
                unsafe {
                    let size = get_region_size(handle, ptr as _)?;
                    get_process_data(handle, ptr as _, size as _)
                }
            }
        }
    };
}

impl_RtlUserProcessParameters!(RTL_USER_PROCESS_PARAMETERS32);
impl_RtlUserProcessParameters!(RTL_USER_PROCESS_PARAMETERS);

pub(crate) struct ProcessParamsReader {
    handle: HANDLE,
    basic: Option<PROCESS_BASIC_INFORMATION>,
    params32: Option<RTL_USER_PROCESS_PARAMETERS32>,
    params64: Option<RTL_USER_PROCESS_PARAMETERS>,
}

impl ProcessParamsReader {
    pub(crate) fn new(handle: &HandleWrapper, refresh_parent: bool) -> Option<Self> {
        let handle = handle.raw();
        let mut pwow32info = MaybeUninit::<*const c_void>::uninit();

        unsafe {
            if NtQueryInformationProcess(
                handle,
                ProcessWow64Information,
                pwow32info.as_mut_ptr().cast(),
                size_of::<*const c_void>() as u32,
                null_mut(),
            )
            .is_err()
            {
                sinf_debug!("Unable to check WOW64 information about the process");
                return None;
            }
        }

        let pwow32info = unsafe { pwow32info.assume_init() };
        let mut reader = Self {
            handle,
            basic: None,
            params32: None,
            params64: None,
        };

        if refresh_parent || pwow32info.is_null() {
            let mut pbasicinfo = MaybeUninit::<PROCESS_BASIC_INFORMATION>::uninit();
            unsafe {
                if NtQueryInformationProcess(
                    handle,
                    ProcessBasicInformation,
                    pbasicinfo.as_mut_ptr().cast(),
                    size_of::<PROCESS_BASIC_INFORMATION>() as u32,
                    null_mut(),
                )
                .is_err()
                {
                    sinf_debug!("Unable to get basic process information");
                } else {
                    reader.basic = Some(pbasicinfo.assume_init());
                }
            }
        }

        unsafe {
            if pwow32info.is_null() {
                let Some(pinfo) = reader.basic.as_ref() else {
                    return Some(reader);
                };

                let mut peb = MaybeUninit::<PEB>::uninit();
                if ReadProcessMemory(
                    handle,
                    pinfo.PebBaseAddress.cast(),
                    peb.as_mut_ptr().cast(),
                    size_of::<PEB>(),
                    None,
                )
                .is_err()
                {
                    sinf_debug!("Unable to read process PEB");
                    return Some(reader);
                }

                let peb = peb.assume_init();

                let mut proc_params = MaybeUninit::<RTL_USER_PROCESS_PARAMETERS>::uninit();
                if ReadProcessMemory(
                    handle,
                    peb.ProcessParameters.cast(),
                    proc_params.as_mut_ptr().cast(),
                    size_of::<RTL_USER_PROCESS_PARAMETERS>(),
                    None,
                )
                .is_err()
                {
                    sinf_debug!("Unable to read process parameters");
                    return Some(reader);
                }

                reader.params64 = Some(proc_params.assume_init());
            } else {
                let mut peb32 = MaybeUninit::<PEB32>::uninit();
                if ReadProcessMemory(
                    handle,
                    pwow32info,
                    peb32.as_mut_ptr().cast(),
                    size_of::<PEB32>(),
                    None,
                )
                .is_err()
                {
                    sinf_debug!("Unable to read PEB32");
                    return Some(reader);
                }
                let peb32 = peb32.assume_init();

                let mut proc_params = MaybeUninit::<RTL_USER_PROCESS_PARAMETERS32>::uninit();
                if ReadProcessMemory(
                    handle,
                    peb32.ProcessParameters as *mut _,
                    proc_params.as_mut_ptr().cast(),
                    size_of::<RTL_USER_PROCESS_PARAMETERS32>(),
                    None,
                )
                .is_err()
                {
                    sinf_debug!("Unable to read 32 bit process parameters");
                    return Some(reader);
                }

                reader.params32 = Some(proc_params.assume_init());
            }
        }

        Some(reader)
    }

    pub(crate) fn parent_pid(&self) -> Option<Option<u32>> {
        self.basic.as_ref().map(|info| {
            let ppid = info.InheritedFromUniqueProcessId;
            (ppid != 0).then_some(ppid as u32)
        })
    }

    pub(crate) fn command_line(&self) -> Option<Vec<u16>> {
        if *windows_8_1_or_newer() {
            return get_cmd_line_new(self.handle);
        }
        if let Some(params) = &self.params32 {
            return params.get_cmdline(self.handle).ok();
        }
        if let Some(params) = &self.params64 {
            return params.get_cmdline(self.handle).ok();
        }
        None
    }

    pub(crate) fn current_directory(&self) -> Option<Vec<u16>> {
        if let Some(params) = &self.params32 {
            return params.get_cwd(self.handle).ok();
        }
        if let Some(params) = &self.params64 {
            return params.get_cwd(self.handle).ok();
        }
        None
    }

    pub(crate) fn environment(&self) -> Option<Vec<u16>> {
        if let Some(params) = &self.params32 {
            return params.get_environ(self.handle).ok();
        }
        if let Some(params) = &self.params64 {
            return params.get_environ(self.handle).ok();
        }
        None
    }
}

#[cfg(test)]
pub(crate) struct VaClone {
    snapshot: windows::Win32::System::Diagnostics::ProcessSnapshotting::HPSS,
    pid: Pid,
    freed: bool,
}

#[cfg(test)]
impl VaClone {
    pub(crate) fn capture() -> Option<Self> {
        use windows::Win32::System::Diagnostics::ProcessSnapshotting::{
            PSS_CAPTURE_VA_CLONE, PSS_QUERY_VA_CLONE_INFORMATION, PSS_VA_CLONE_INFORMATION,
            PssCaptureSnapshot, PssFreeSnapshot, PssQuerySnapshot,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessId};

        let mut snapshot =
            windows::Win32::System::Diagnostics::ProcessSnapshotting::HPSS::default();
        let mut clone = PSS_VA_CLONE_INFORMATION {
            VaCloneHandle: HANDLE::default(),
        };
        unsafe {
            if PssCaptureSnapshot(
                GetCurrentProcess(),
                PSS_CAPTURE_VA_CLONE,
                None,
                &mut snapshot,
            ) != 0
            {
                return None;
            }
            if PssQuerySnapshot(
                snapshot,
                PSS_QUERY_VA_CLONE_INFORMATION,
                (&mut clone as *mut PSS_VA_CLONE_INFORMATION).cast(),
                size_of::<PSS_VA_CLONE_INFORMATION>() as _,
            ) != 0
            {
                PssFreeSnapshot(GetCurrentProcess(), snapshot);
                return None;
            }
            Some(Self {
                snapshot,
                pid: Pid::from_u32(GetProcessId(clone.VaCloneHandle)),
                freed: false,
            })
        }
    }

    pub(crate) fn pid(&self) -> Pid {
        self.pid
    }

    pub(crate) fn free(mut self) {
        self.free_inner();
    }

    fn free_inner(&mut self) {
        if !self.freed {
            unsafe {
                windows::Win32::System::Diagnostics::ProcessSnapshotting::PssFreeSnapshot(
                    windows::Win32::System::Threading::GetCurrentProcess(),
                    self.snapshot,
                );
            }
            self.freed = true;
        }
    }
}

#[cfg(test)]
impl Drop for VaClone {
    fn drop(&mut self) {
        self.free_inner();
    }
}
