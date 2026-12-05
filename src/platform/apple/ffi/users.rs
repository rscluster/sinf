use std::ffi::c_void;
use std::ptr::null_mut;

use objc2_core_foundation::{
    CFArray, CFRetained, CFString, CFStringBuiltInEncodings, kCFAllocatorDefault, kCFAllocatorNull,
};
use objc2_open_directory::{
    ODNodeRef, ODQueryRef, ODRecordRef, kODAttributeTypePrimaryGroupID, kODAttributeTypeRecordName,
    kODAttributeTypeUniqueID, kODRecordTypeUsers, kODSessionDefault,
};

pub(crate) struct UserRecord {
    pub(crate) name: String,
    pub(crate) uid: String,
    pub(crate) gid: String,
}

pub(crate) fn local_users() -> Vec<UserRecord> {
    let node_name = b"/Local/Default\0";
    let mut users = Vec::new();

    unsafe {
        let node_name = CFString::with_c_string_no_copy(
            None,
            node_name.as_ptr() as *const _,
            CFStringBuiltInEncodings::EncodingMacRoman.0,
            kCFAllocatorNull,
        );
        let node_ref = ODNodeRef::with_name(
            kCFAllocatorDefault,
            kODSessionDefault,
            node_name.as_deref(),
            null_mut(),
        );
        if node_ref.is_none() {
            sinf_debug!("get_users failed: `ODNodeRef::with_name` returned nothing");
            return users;
        }
        let Some(attr_name) = kODAttributeTypeRecordName else {
            sinf_debug!("Cannot get attribute for user name");
            return users;
        };
        let Some(attr_uid) = kODAttributeTypeUniqueID else {
            sinf_debug!("Cannot get attribute for user id");
            return users;
        };
        let Some(attr_gid) = kODAttributeTypePrimaryGroupID else {
            sinf_debug!("Cannot get attribute for user group id");
            return users;
        };
        #[allow(clippy::missing_transmute_annotations)]
        let attributes: CFRetained<CFArray<CFString>> = CFArray::from_objects(&[
            // NSString <-> CFString conversion is "toll-free bridging".
            std::mem::transmute::<_, &CFString>(attr_name),
            std::mem::transmute::<_, &CFString>(attr_uid),
            std::mem::transmute::<_, &CFString>(attr_gid),
        ]);
        let Some(query) = ODQueryRef::with_node(
            kCFAllocatorDefault,
            node_ref.as_deref(),
            // NSString <-> CFString conversion is "toll-free bridging".
            kODRecordTypeUsers.map(|v| std::mem::transmute(v)),
            None,
            0,
            None,
            Some(&attributes),
            0,
            null_mut(),
        ) else {
            sinf_debug!("get_users failed: `ODQueryRef::with_node` returned nothing");
            return users;
        };
        let Some(results) = ODQueryRef::results(&query, false, null_mut()) else {
            sinf_debug!("get_users failed: `ODQueryRef::results` returned nothing");
            return users;
        };
        let len = results.count();
        for i in 0..len {
            if let Some(user) = record_to_user(results.value_at_index(i)) {
                users.push(user);
            }
        }
    }

    users
}

fn record_to_user(result: *const c_void) -> Option<UserRecord> {
    if result.is_null() {
        return None;
    }
    unsafe {
        let result: &ODRecordRef = &*(result as *const _);

        let values = result.values(kODAttributeTypeRecordName, null_mut())?;
        let values = values.cast_unchecked::<CFString>();
        let name = values.get(0).map(|v| v.to_string())?;

        let values = result.values(kODAttributeTypeUniqueID, null_mut())?;
        let values = values.cast_unchecked::<CFString>();
        let uid = values.get(0).map(|v| v.to_string())?;

        let values = result.values(kODAttributeTypePrimaryGroupID, null_mut())?;
        let values = values.cast_unchecked::<CFString>();
        let gid = values.get(0).map(|v| v.to_string())?;

        Some(UserRecord { name, uid, gid })
    }
}
