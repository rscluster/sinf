#[cfg(feature = "user")]
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW};
use windows::Win32::Security::{CopySid, GetLengthSid, IsValidSid, PSID};
#[cfg(feature = "user")]
use windows::Win32::Security::{LookupAccountNameW, LookupAccountSidW, SidTypeUnknown};
use windows::core::{PCWSTR, PWSTR};

use super::to_utf8_str;

/// Copies a raw SID into an owned byte buffer.
///
/// # Safety
///
/// `psid` must point to a valid SID.
pub(crate) unsafe fn copy_sid(psid: PSID) -> Option<Vec<u8>> {
    if psid.is_invalid() {
        return None;
    }

    if unsafe { !IsValidSid(psid).as_bool() } {
        return None;
    }

    let length = unsafe { GetLengthSid(psid) };
    let mut sid = vec![0; length as usize];

    if unsafe { CopySid(length, PSID(sid.as_mut_ptr().cast()), psid).is_err() } {
        sinf_debug!("CopySid failed: {:?}", std::io::Error::last_os_error());
        return None;
    }

    // This code assumes the internal SID structure, and the assumptions hold only when the revision is 1:
    assert_eq!(sid[0], 1, "Expected SID revision to be 1");

    Some(sid)
}

pub(crate) fn is_valid_sid(sid: &[u8]) -> bool {
    if sid.is_empty() {
        return false;
    }
    unsafe { IsValidSid(PSID(sid.as_ptr() as *mut std::ffi::c_void)).as_bool() }
}

#[cfg(feature = "user")]
pub(crate) fn from_account_name(name: &str) -> Option<Vec<u8>> {
    let mut account: Vec<u16> = name.encode_utf16().collect();
    account.push(0);

    unsafe {
        let mut sid_len = 0u32;
        let mut domain_len = 0u32;
        let mut sid_type = SidTypeUnknown;

        let result = LookupAccountNameW(
            PCWSTR::null(),
            PCWSTR::from_raw(account.as_ptr()),
            None,
            &mut sid_len,
            None,
            &mut domain_len,
            &mut sid_type,
        );
        if let Err(err) = result
            && err.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        {
            sinf_debug!("LookupAccountNameW failed for {name:?}: {err:?}");
            return None;
        }
        if sid_len == 0 {
            return None;
        }

        let mut sid = vec![0u8; sid_len as usize];
        let mut domain = vec![0u16; domain_len as usize];

        if LookupAccountNameW(
            PCWSTR::null(),
            PCWSTR::from_raw(account.as_ptr()),
            Some(PSID(sid.as_mut_ptr().cast())),
            &mut sid_len,
            Some(PWSTR::from_raw(domain.as_mut_ptr())),
            &mut domain_len,
            &mut sid_type,
        )
        .is_err()
        {
            sinf_debug!(
                "LookupAccountNameW failed for {name:?}: {:?}",
                std::io::Error::last_os_error()
            );
            return None;
        }

        copy_sid(PSID(sid.as_mut_ptr().cast()))
    }
}

#[cfg(feature = "user")]
pub(crate) fn with_rid(sid: &[u8], rid: u32) -> Option<Vec<u8>> {
    let mut sid = sid.to_vec();
    let count = *sid.get(1)? as usize;
    if count == 0 {
        return None;
    }
    let offset = 8 + (count - 1) * 4;
    let end = offset.checked_add(4)?;
    if end > sid.len() {
        return None;
    }
    sid[offset..end].copy_from_slice(&rid.to_le_bytes());

    if !is_valid_sid(&sid) {
        return None;
    }

    Some(sid)
}

#[cfg(feature = "user")]
pub(crate) fn account_name(sid: &[u8]) -> Option<String> {
    if sid.is_empty() {
        return None;
    }

    unsafe {
        let mut name_len = 0;
        let mut domain_len = 0;
        let mut name_use = SidTypeUnknown;

        let sid = PSID(sid.as_ptr() as *mut std::ffi::c_void);
        if let Err(err) = LookupAccountSidW(
            PCWSTR::null(),
            sid,
            None,
            &mut name_len,
            None,
            &mut domain_len,
            &mut name_use,
        ) && err.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        {
            sinf_debug!("LookupAccountSidW failed: {:?}", err);
            return None;
        }

        let mut name = vec![0; name_len as usize];

        // Reset the length to 0 because the domain is still passed as a NULL pointer.
        domain_len = 0;

        if LookupAccountSidW(
            PCWSTR::null(),
            sid,
            Some(PWSTR::from_raw(name.as_mut_ptr())),
            &mut name_len,
            None,
            &mut domain_len,
            &mut name_use,
        )
        .is_err()
        {
            sinf_debug!(
                "LookupAccountSidW failed: {:?}",
                std::io::Error::last_os_error()
            );
            return None;
        }

        Some(to_utf8_str(PWSTR::from_raw(name.as_mut_ptr())))
    }
}

pub(crate) fn to_string(sid: &[u8]) -> Option<String> {
    if sid.is_empty() {
        return None;
    }

    unsafe {
        let mut string_sid = PWSTR::null();
        if let Err(_err) =
            ConvertSidToStringSidW(PSID(sid.as_ptr() as *mut std::ffi::c_void), &mut string_sid)
        {
            sinf_debug!("ConvertSidToStringSidW failed: {:?}", _err);
            return None;
        }
        let result = to_utf8_str(string_sid);
        let _err = LocalFree(Some(HLOCAL(string_sid.0 as _)));
        Some(result)
    }
}

pub(crate) fn from_string(s: &str) -> Result<Vec<u8>, String> {
    let mut string_sid: Vec<u16> = s.encode_utf16().collect();
    string_sid.push(0);

    unsafe {
        let mut psid = PSID::default();
        if let Err(err) = ConvertStringSidToSidW(PCWSTR::from_raw(string_sid.as_ptr()), &mut psid) {
            return Err(format!("ConvertStringSidToSidW failed: {err:?}"));
        }
        let sid = copy_sid(psid);
        let _err = LocalFree(Some(HLOCAL(psid.0 as _)));

        sid.ok_or_else(|| "ConvertStringSidToSidW produced an invalid SID".to_owned())
    }
}
