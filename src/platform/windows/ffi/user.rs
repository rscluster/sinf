use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS, LUID};
use windows::Win32::NetworkManagement::NetManagement::{
    FILTER_NORMAL_ACCOUNT, LG_INCLUDE_INDIRECT, LOCALGROUP_INFO_0, LOCALGROUP_USERS_INFO_0,
    MAX_PREFERRED_LENGTH, NERR_Success, NetApiBufferFree, NetLocalGroupEnum, NetUserEnum,
    NetUserGetInfo, NetUserGetLocalGroups, USER_INFO_0, USER_INFO_4, USER_INFO_23,
};
use windows::Win32::Security::Authentication::Identity::{
    LsaEnumerateLogonSessions, LsaFreeReturnBuffer, LsaGetLogonSessionData,
    SECURITY_LOGON_SESSION_DATA, SECURITY_LOGON_TYPE,
};
use windows::core::PCWSTR;

use super::sid as sid_ffi;
use super::to_utf8_str;

pub(crate) struct LocalUser {
    pub(crate) name: String,
    pub(crate) sid: Vec<u8>,
    pub(crate) primary_group_rid: Option<u32>,
}

pub(crate) struct LogonSession {
    pub(crate) sid: Vec<u8>,
    pub(crate) user_name: Option<String>,
    pub(crate) is_network: bool,
}

struct NetApiBuffer<T>(*mut T);

impl<T> Drop for NetApiBuffer<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { NetApiBufferFree(Some(self.0.cast())) };
        }
    }
}

impl<T> Default for NetApiBuffer<T> {
    fn default() -> Self {
        Self(null_mut())
    }
}

impl<T> NetApiBuffer<T> {
    fn inner_mut(&mut self) -> &mut *mut T {
        assert!(self.0.is_null());
        &mut self.0
    }

    unsafe fn inner_mut_as_bytes(&mut self) -> &mut *mut u8 {
        unsafe { &mut *(self.inner_mut() as *mut *mut T as *mut *mut u8) }
    }
}

struct LsaBuffer<T>(*mut T);

impl<T> Drop for LsaBuffer<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _r = unsafe { LsaFreeReturnBuffer(self.0 as *mut _) };
        }
    }
}

impl<T> Default for LsaBuffer<T> {
    fn default() -> Self {
        Self(null_mut())
    }
}

impl<T> LsaBuffer<T> {
    fn inner_mut(&mut self) -> &mut *mut T {
        assert!(self.0.is_null());
        &mut self.0
    }
}

fn primary_group_rid(user_name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut info: NetApiBuffer<USER_INFO_4> = Default::default();
        if NetUserGetInfo(PCWSTR::null(), user_name, 4, info.inner_mut_as_bytes()) != NERR_Success
            || info.0.is_null()
        {
            return None;
        }
        let rid = (*info.0).usri4_primary_group_id;
        (rid != 0).then_some(rid)
    }
}

pub(crate) fn primary_group_rid_for_account(name: &str) -> Option<u32> {
    let mut name_wide: Vec<u16> = name.encode_utf16().collect();
    name_wide.push(0);
    primary_group_rid(PCWSTR::from_raw(name_wide.as_ptr()))
}

pub(crate) fn local_users() -> Vec<LocalUser> {
    let mut users = Vec::new();
    let mut resume_handle: u32 = 0;

    unsafe {
        loop {
            let mut buffer: NetApiBuffer<USER_INFO_0> = Default::default();
            let mut nb_read = 0;
            let mut total = 0;
            let status = NetUserEnum(
                PCWSTR::null(),
                0,
                FILTER_NORMAL_ACCOUNT,
                buffer.inner_mut_as_bytes(),
                MAX_PREFERRED_LENGTH,
                &mut nb_read,
                &mut total,
                Some(&mut resume_handle),
            );
            if status == NERR_Success || status == ERROR_MORE_DATA.0 {
                if !buffer.0.is_null() {
                    let entries = std::slice::from_raw_parts(buffer.0, nb_read as _);
                    for entry in entries {
                        if entry.usri0_name.is_null() {
                            continue;
                        }

                        let mut user: NetApiBuffer<USER_INFO_23> = Default::default();
                        if NetUserGetInfo(
                            PCWSTR::null(),
                            PCWSTR::from_raw(entry.usri0_name.as_ptr()),
                            23,
                            user.inner_mut_as_bytes(),
                        ) == NERR_Success
                            && !user.0.is_null()
                            && let Some(sid) = sid_ffi::copy_sid((*user.0).usri23_user_sid)
                        {
                            let c_name = PCWSTR(entry.usri0_name.0 as *const _);
                            users.push(LocalUser {
                                name: to_utf8_str(entry.usri0_name),
                                sid,
                                primary_group_rid: primary_group_rid(c_name),
                            });
                        }
                    }
                }
            } else {
                sinf_debug!(
                    "NetUserEnum error: {}",
                    if status == windows::Win32::Foundation::ERROR_ACCESS_DENIED.0 {
                        "access denied"
                    } else if status == windows::Win32::Foundation::ERROR_INVALID_LEVEL.0 {
                        "invalid level"
                    } else {
                        "unknown error"
                    }
                );
            }
            if status != ERROR_MORE_DATA.0 {
                break;
            }
        }
    }

    users
}

pub(crate) fn logon_sessions() -> Vec<LogonSession> {
    let mut sessions = Vec::new();

    unsafe {
        let mut nb_sessions = 0;
        let mut uids: LsaBuffer<LUID> = Default::default();
        if LsaEnumerateLogonSessions(&mut nb_sessions, uids.inner_mut()).is_err() {
            sinf_debug!("LsaEnumerateLogonSessions failed");
            return sessions;
        }
        if uids.0.is_null() {
            return sessions;
        }

        let entries = std::slice::from_raw_parts_mut(uids.0, nb_sessions as _);
        for entry in entries {
            let mut data: LsaBuffer<SECURITY_LOGON_SESSION_DATA> = Default::default();
            if LsaGetLogonSessionData(entry, data.inner_mut()).is_ok() && !data.0.is_null() {
                let data = &*data.0;
                let Some(sid) = sid_ffi::copy_sid(data.Sid) else {
                    continue;
                };

                let user_name = if data.UserName.Buffer.is_null() {
                    None
                } else {
                    Some(String::from_utf16_lossy(std::slice::from_raw_parts(
                        data.UserName.Buffer.as_ptr(),
                        data.UserName.Length as usize / size_of::<u16>(),
                    )))
                };

                sessions.push(LogonSession {
                    sid,
                    user_name,
                    is_network: data.LogonType == SECURITY_LOGON_TYPE::Network.0 as u32,
                });
            }
        }
    }

    sessions
}

pub(crate) fn local_group_names() -> Vec<String> {
    let mut groups = Vec::new();

    unsafe {
        let mut nb_entries = 0;
        let mut total_entries_hint = 0;
        let mut handle = 0;
        loop {
            let mut buff: NetApiBuffer<LOCALGROUP_INFO_0> = Default::default();
            let res = NetLocalGroupEnum(
                None,
                0, // Level 0 retrieves only the group names.
                buff.inner_mut_as_bytes(),
                MAX_PREFERRED_LENGTH,
                &mut nb_entries,
                &mut total_entries_hint,
                Some(&mut handle),
            );
            if res != ERROR_SUCCESS.0 && res != ERROR_MORE_DATA.0 {
                sinf_debug!("NetLocalGroupEnum failed: {res:?}");
                break;
            }
            if !buff.0.is_null() {
                let entries = std::slice::from_raw_parts(buff.0, nb_entries as usize);
                for entry in entries {
                    groups.push(to_utf8_str(entry.lgrpi0_name));
                }
            }
            if res != ERROR_MORE_DATA.0 {
                break;
            }
        }
    }

    groups
}

pub(crate) fn groups_for_user(name: &str) -> Vec<String> {
    let mut username: Vec<u16> = name.encode_utf16().collect();
    username.push(0);
    let username = PCWSTR::from_raw(username.as_ptr());

    let mut groups = Vec::new();
    let mut nb_entries = 0;
    let mut total_entries = 0;
    let mut buf: NetApiBuffer<LOCALGROUP_USERS_INFO_0> = NetApiBuffer::default();

    let status = unsafe {
        NetUserGetLocalGroups(
            PCWSTR::null(),
            username,
            0,
            LG_INCLUDE_INDIRECT,
            buf.inner_mut_as_bytes(),
            MAX_PREFERRED_LENGTH,
            &mut nb_entries,
            &mut total_entries,
        )
    };

    if status == NERR_Success {
        if !buf.0.is_null() {
            unsafe {
                let entries = std::slice::from_raw_parts(buf.0, nb_entries as _);
                groups.extend(entries.iter().map(|entry| to_utf8_str(entry.lgrui0_name)));
            }
        }
    } else {
        sinf_debug!("NetUserGetLocalGroups failed with ret code {}", status);
    }

    groups
}
