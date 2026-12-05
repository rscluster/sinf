use std::{fmt::Display, str::FromStr};

use crate::sys::ffi::sid as sid_ffi;

#[doc = "Opaque type encapsulating a Windows SID."]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sid {
    sid: Vec<u8>,
}

impl Sid {
    /// Creates an `Sid` from an owned raw SID byte buffer.
    pub(crate) fn from_bytes(sid: Vec<u8>) -> Option<Self> {
        sid_ffi::is_valid_sid(&sid).then_some(Self { sid })
    }

    /// Resolves an account or group name to a SID.
    #[cfg(feature = "user")]
    pub(crate) fn from_account_name(name: &str) -> Option<Self> {
        Self::from_bytes(sid_ffi::from_account_name(name)?)
    }

    /// Returns this SID with its last subauthority replaced by `rid`.
    #[cfg(feature = "user")]
    pub(crate) fn with_rid(&self, rid: u32) -> Option<Self> {
        Self::from_bytes(sid_ffi::with_rid(&self.sid, rid)?)
    }

    /// Retrieves the account name of this SID.
    #[cfg(feature = "user")]
    pub(crate) fn account_name(&self) -> Option<String> {
        sid_ffi::account_name(&self.sid)
    }
}

impl Display for Sid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string_sid = sid_ffi::to_string(&self.sid).ok_or(std::fmt::Error)?;

        write!(f, "{string_sid}")
    }
}

impl FromStr for Sid {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_bytes(sid_ffi::from_string(s)?)
            .ok_or_else(|| "ConvertStringSidToSidW produced an invalid SID".to_owned())
    }
}

#[cfg(all(test, feature = "user"))]
mod tests {
    use super::Sid;
    use std::str::FromStr;

    #[test]
    fn with_rid_replaces_last_subauthority() {
        let sid = Sid::from_str("S-1-5-21-1-2-3-1001").expect("valid SID");
        let group = sid.with_rid(513).expect("valid replacement");
        assert_eq!(group.to_string(), "S-1-5-21-1-2-3-513");
    }

    #[test]
    fn resolves_current_user_name() {
        let Ok(name) = std::env::var("USERNAME") else {
            return;
        };
        assert!(
            Sid::from_account_name(&name).is_some(),
            "failed to resolve the current user SID"
        );
    }

    #[test]
    fn with_rid_handles_authority_zero() {
        let sid = Sid::from_str("S-1-0-0").expect("valid SID");
        assert_eq!(
            sid.with_rid(1).map(|sid| sid.to_string()),
            Some("S-1-0-1".into())
        );
    }
}
