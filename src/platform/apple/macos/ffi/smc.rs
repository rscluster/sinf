use std::mem;
use std::sync::Arc;

use libc::{c_char, c_int, c_void};
use objc2_io_kit::{
    IOConnectCallStructMethod, IOServiceClose, IOServiceOpen, io_connect_t, kIOReturnSuccess,
};

#[cfg_attr(feature = "debug", derive(Eq, Hash, PartialEq))]
#[derive(Clone)]
#[repr(C)]
pub(crate) struct Val_t {
    pub key: [i8; 5],
    pub data_size: u32,
    pub data_type: [i8; 5],
    pub bytes: [i8; 32],
}

#[cfg_attr(feature = "debug", derive(Debug, Eq, Hash, PartialEq))]
#[repr(C)]
pub(crate) struct KeyData_vers_t {
    pub major: u8,
    pub minor: u8,
    pub build: u8,
    pub reserved: [u8; 1],
    pub release: u16,
}

#[cfg_attr(feature = "debug", derive(Debug, Eq, Hash, PartialEq))]
#[repr(C)]
pub(crate) struct KeyData_pLimitData_t {
    pub version: u16,
    pub length: u16,
    pub cpu_plimit: u32,
    pub gpu_plimit: u32,
    pub mem_plimit: u32,
}

#[cfg_attr(feature = "debug", derive(Debug, Eq, Hash, PartialEq))]
#[repr(C)]
pub(crate) struct KeyData_keyInfo_t {
    pub data_size: u32,
    pub data_type: u32,
    pub data_attributes: u8,
}

#[cfg_attr(feature = "debug", derive(Debug, Eq, Hash, PartialEq))]
#[repr(C)]
pub(crate) struct KeyData_t {
    pub key: u32,
    pub vers: KeyData_vers_t,
    pub p_limit_data: KeyData_pLimitData_t,
    pub key_info: KeyData_keyInfo_t,
    pub result: u8,
    pub status: u8,
    pub data8: u8,
    pub data32: u32,
    pub bytes: [i8; 32],
}

pub(crate) const KERNEL_INDEX_SMC: i32 = 2;
pub(crate) const SMC_CMD_READ_KEYINFO: u8 = 9;
pub(crate) const SMC_CMD_READ_BYTES: u8 = 5;

/// Owns an `IOServiceOpen` connection to `AppleSMC`.
pub(crate) struct SmcConnection(io_connect_t);

impl SmcConnection {
    // Code from https://github.com/Chris911/iStats.
    pub(crate) fn new() -> Option<Self> {
        let service = crate::sys::ffi::io_kit::matching_service(c"AppleSMC")?;

        let mut connection = 0;
        let result = unsafe {
            IOServiceOpen(
                service.raw(),
                crate::sys::ffi::mach::mach_task_self(),
                0,
                &mut connection,
            )
        };
        if result != kIOReturnSuccess {
            sinf_debug!("Error: IOServiceOpen() = {}", result);
            return None;
        }
        if connection == 0 {
            sinf_debug!("Error: IOServiceOpen() succeeded but returned invalid descriptor...");
            return None;
        }

        Some(Self(connection))
    }

    pub(crate) fn temperature(&self, key: &[i8]) -> Option<f32> {
        get_temperature(self.0, key)
    }
}

impl Drop for SmcConnection {
    fn drop(&mut self) {
        IOServiceClose(self.0);
    }
}

/// A cached SMC key query, tied to a shared `SmcConnection`.
pub(crate) struct SmcKey {
    connection: Arc<SmcConnection>,
    input_structure: KeyData_t,
    val: Val_t,
}

impl SmcKey {
    pub(crate) fn new(connection: Arc<SmcConnection>, key: &[i8]) -> Option<Self> {
        // SAFETY: `connection` owns a live SMC connection and `key` is a valid SMC key.
        let (input_structure, val) = unsafe { get_key_size(connection.0, key) }.ok()?;
        Some(Self {
            connection,
            input_structure,
            val,
        })
    }

    pub(crate) fn temperature(&self) -> Option<f32> {
        get_temperature_inner(self.connection.0, &self.input_structure, &self.val)
    }
}

unsafe fn perform_call(
    connection: io_connect_t,
    index: c_int,
    input_structure: *const KeyData_t,
    output_structure: *mut KeyData_t,
) -> i32 {
    let mut structure_output_size = mem::size_of::<KeyData_t>();

    unsafe {
        IOConnectCallStructMethod(
            connection,
            index as u32,
            input_structure.cast(),
            mem::size_of::<KeyData_t>(),
            output_structure.cast(),
            &mut structure_output_size,
        )
    }
}

// Adapted from https://github.com/lavoiesl/osx-cpu-temp/blob/master/smc.c#L28
#[inline]
fn strtoul(s: &[i8]) -> u32 {
    unsafe {
        ((*s.get_unchecked(0) as u32) << (3u32 << 3))
            + ((*s.get_unchecked(1) as u32) << (2u32 << 3))
            + ((*s.get_unchecked(2) as u32) << (1u32 << 3))
            + (*s.get_unchecked(3) as u32)
    }
}

#[inline]
unsafe fn ultostr(s: *mut c_char, val: u32) {
    unsafe {
        *s.offset(0) = ((val >> 24) % 128) as i8;
        *s.offset(1) = ((val >> 16) % 128) as i8;
        *s.offset(2) = ((val >> 8) % 128) as i8;
        *s.offset(3) = (val % 128) as i8;
        *s.offset(4) = 0;
    }
}

unsafe fn get_key_size(con: io_connect_t, key: &[i8]) -> Result<(KeyData_t, Val_t), i32> {
    unsafe {
        let mut input_structure: KeyData_t = mem::zeroed::<KeyData_t>();
        let mut output_structure: KeyData_t = mem::zeroed::<KeyData_t>();
        let mut val: Val_t = mem::zeroed::<Val_t>();

        input_structure.key = strtoul(key);
        input_structure.data8 = SMC_CMD_READ_KEYINFO;

        let result = perform_call(
            con,
            KERNEL_INDEX_SMC,
            &input_structure,
            &mut output_structure,
        );
        if result != kIOReturnSuccess {
            return Err(result);
        }

        val.data_size = output_structure.key_info.data_size;
        ultostr(
            val.data_type.as_mut_ptr(),
            output_structure.key_info.data_type,
        );
        input_structure.key_info.data_size = val.data_size;
        input_structure.data8 = SMC_CMD_READ_BYTES;
        Ok((input_structure, val))
    }
}

unsafe fn read_key(
    con: io_connect_t,
    input_structure: &KeyData_t,
    mut val: Val_t,
) -> Result<Val_t, i32> {
    unsafe {
        let mut output_structure: KeyData_t = mem::zeroed::<KeyData_t>();

        #[allow(non_upper_case_globals)]
        match perform_call(
            con,
            KERNEL_INDEX_SMC,
            input_structure,
            &mut output_structure,
        ) {
            kIOReturnSuccess => {
                libc::memcpy(
                    val.bytes.as_mut_ptr() as *mut c_void,
                    output_structure.bytes.as_mut_ptr() as *mut c_void,
                    mem::size_of::<[u8; 32]>(),
                );
                Ok(val)
            }
            result => Err(result),
        }
    }
}

fn get_temperature_inner(
    con: io_connect_t,
    input_structure: &KeyData_t,
    original_val: &Val_t,
) -> Option<f32> {
    unsafe {
        if let Ok(val) = read_key(con, input_structure, (*original_val).clone())
            && val.data_size > 0
            && libc::strcmp(val.data_type.as_ptr(), c"sp78".as_ptr()) == 0
        {
            // Convert the sp78 value to a temperature.
            let x = (i32::from(val.bytes[0]) << 6) + (i32::from(val.bytes[1]) >> 2);
            return Some(x as f32 / 64f32);
        }
    }
    None
}

fn get_temperature(con: io_connect_t, key: &[i8]) -> Option<f32> {
    unsafe {
        let (input_structure, val) = get_key_size(con, key).ok()?;
        get_temperature_inner(con, &input_structure, &val)
    }
}
