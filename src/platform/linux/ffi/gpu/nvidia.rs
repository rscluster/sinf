use libc::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::mem::MaybeUninit;
use std::ptr::null_mut;

#[repr(C)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
struct NvmlMemory {
    total: c_ulonglong,
    free: c_ulonglong,
    used: c_ulonglong,
}

#[repr(C)]
struct NvmlPciInfo {
    bus_id_legacy: [c_char; 16],
    domain: c_uint,
    bus: c_uint,
    device: c_uint,
    pci_device_id: c_uint,
    pci_sub_system_id: c_uint,
    bus_id: [c_char; 32],
}

type NvmlReturn = c_int;
type NvmlDeviceHandle = *mut c_void;

type NvmlInitFn = unsafe extern "C" fn() -> NvmlReturn;
type NvmlShutdownFn = unsafe extern "C" fn() -> NvmlReturn;
type NvmlDeviceGetCountFn = unsafe extern "C" fn(*mut c_uint) -> NvmlReturn;
type NvmlDeviceGetHandleByIndexFn =
    unsafe extern "C" fn(c_uint, *mut NvmlDeviceHandle) -> NvmlReturn;
type NvmlDeviceGetNameFn =
    unsafe extern "C" fn(NvmlDeviceHandle, *mut c_char, c_uint) -> NvmlReturn;
type NvmlDeviceGetUtilizationRatesFn =
    unsafe extern "C" fn(NvmlDeviceHandle, *mut NvmlUtilization) -> NvmlReturn;
type NvmlDeviceGetMemoryInfoFn =
    unsafe extern "C" fn(NvmlDeviceHandle, *mut NvmlMemory) -> NvmlReturn;
type NvmlDeviceGetPciInfo = unsafe extern "C" fn(NvmlDeviceHandle, *mut NvmlPciInfo) -> NvmlReturn;

const NVML_SUCCESS: NvmlReturn = 0;
const NVML_DEVICE_NAME_V2_BUFFER_SIZE: usize = 96;

pub(crate) struct NvmlDeviceInfo {
    pub(crate) bus_id: String,
    pub(crate) name: Option<String>,
    pub(crate) utilization_gpu: Option<u32>,
    pub(crate) memory_total: Option<u64>,
    pub(crate) memory_used: Option<u64>,
}

// SAFETY: NVML is documented as thread-safe. `NvmlLibrary` only exposes shared
// access through safe methods, and every mutation requires `&mut Gpus`.
unsafe impl Send for NvmlLibrary {}
// SAFETY: See the `Send` impl above; no shared reference can call a mutating
// NVML entry point.
unsafe impl Sync for NvmlLibrary {}

pub(crate) struct NvmlLibrary {
    lib_handle: *mut c_void,
    init: NvmlInitFn,
    shutdown: NvmlShutdownFn,
    get_count: NvmlDeviceGetCountFn,
    get_handle: NvmlDeviceGetHandleByIndexFn,
    get_name: NvmlDeviceGetNameFn,
    get_utilization: NvmlDeviceGetUtilizationRatesFn,
    get_memory_info: NvmlDeviceGetMemoryInfoFn,
    get_pci_info: NvmlDeviceGetPciInfo,
}

impl NvmlLibrary {
    pub(crate) fn load() -> Option<Self> {
        let lib_name = c"libnvidia-ml.so.1";
        // SAFETY: `lib_name` is a valid NUL-terminated string.
        unsafe {
            let lib_handle = libc::dlopen(lib_name.as_ptr(), libc::RTLD_NOW);
            if lib_handle.is_null() {
                sinf_debug!("Failed to find or load {lib_name:?}");
                return None;
            }
            match Self::load_symbols(lib_handle) {
                Some(ret) => Some(ret),
                None => {
                    libc::dlclose(lib_handle);
                    None
                }
            }
        }
    }

    unsafe fn load_symbols(lib_handle: *mut c_void) -> Option<Self> {
        // SAFETY: the caller owns a valid library handle for the duration of the call.
        unsafe {
            Some(Self {
                lib_handle,
                init: load_sym!(lib_handle, c"nvmlInit_v2", NvmlInitFn)?,
                shutdown: load_sym!(lib_handle, c"nvmlShutdown", NvmlShutdownFn)?,
                get_count: load_sym!(lib_handle, c"nvmlDeviceGetCount_v2", NvmlDeviceGetCountFn,)?,
                get_handle: load_sym!(
                    lib_handle,
                    c"nvmlDeviceGetHandleByIndex_v2",
                    NvmlDeviceGetHandleByIndexFn,
                )?,
                get_name: load_sym!(lib_handle, c"nvmlDeviceGetName", NvmlDeviceGetNameFn)?,
                get_utilization: load_sym!(
                    lib_handle,
                    c"nvmlDeviceGetUtilizationRates",
                    NvmlDeviceGetUtilizationRatesFn,
                )?,
                get_memory_info: load_sym!(
                    lib_handle,
                    c"nvmlDeviceGetMemoryInfo",
                    NvmlDeviceGetMemoryInfoFn,
                )?,
                get_pci_info: load_sym!(
                    lib_handle,
                    c"nvmlDeviceGetPciInfo_v3",
                    NvmlDeviceGetPciInfo,
                )?,
            })
        }
    }

    pub(crate) fn devices(&self) -> Vec<NvmlDeviceInfo> {
        let mut devices = Vec::new();
        // SAFETY: all function pointers were loaded from the live library and
        // NVML requires initialization before its entry points are called.
        unsafe {
            if (self.init)() != NVML_SUCCESS {
                sinf_debug!("Failed to initialize NVML context.");
                return devices;
            }
            let _shutdown = NvmlShutdownGuard {
                shutdown: self.shutdown,
            };
            let mut device_count: c_uint = 0;
            if (self.get_count)(&mut device_count) != NVML_SUCCESS {
                sinf_debug!("Failed to retrieve device count.");
                return devices;
            }

            for index in 0..device_count {
                let mut device_handle: NvmlDeviceHandle = null_mut();
                if (self.get_handle)(index, &mut device_handle) != NVML_SUCCESS {
                    sinf_debug!("Failed to get handle for GPU {index}");
                    continue;
                }

                let mut pci_info = MaybeUninit::<NvmlPciInfo>::uninit();
                if (self.get_pci_info)(device_handle, pci_info.as_mut_ptr()) != NVML_SUCCESS {
                    sinf_debug!("Failed to get PCI for GPU {index}");
                    continue;
                }
                let pci_info = pci_info.assume_init();
                let Some(bus_id) = c_array_to_string(&pci_info.bus_id) else {
                    continue;
                };

                let mut name_buffer = [0 as c_char; NVML_DEVICE_NAME_V2_BUFFER_SIZE];
                let name = if (self.get_name)(
                    device_handle,
                    name_buffer.as_mut_ptr(),
                    NVML_DEVICE_NAME_V2_BUFFER_SIZE as c_uint,
                ) == NVML_SUCCESS
                {
                    c_array_to_string(&name_buffer)
                } else {
                    None
                };

                let mut utilization = NvmlUtilization { gpu: 0, memory: 0 };
                let utilization_gpu = ((self.get_utilization)(device_handle, &mut utilization)
                    == NVML_SUCCESS)
                    .then_some(utilization.gpu);

                let mut mem_info = NvmlMemory {
                    total: 0,
                    free: 0,
                    used: 0,
                };
                let memory = ((self.get_memory_info)(device_handle, &mut mem_info) == NVML_SUCCESS)
                    .then_some((mem_info.total, mem_info.used));

                devices.push(NvmlDeviceInfo {
                    bus_id,
                    name,
                    utilization_gpu,
                    memory_total: memory.map(|(total, _)| total),
                    memory_used: memory.map(|(_, used)| used),
                });
            }
        }
        devices
    }
}

impl Drop for NvmlLibrary {
    fn drop(&mut self) {
        // SAFETY: `lib_handle` was returned by `dlopen` and is not used elsewhere.
        unsafe {
            libc::dlclose(self.lib_handle);
        }
    }
}

struct NvmlShutdownGuard {
    shutdown: NvmlShutdownFn,
}

impl Drop for NvmlShutdownGuard {
    fn drop(&mut self) {
        // SAFETY: `shutdown` was loaded from the live NVML library and `init` succeeded.
        unsafe {
            (self.shutdown)();
        }
    }
}

fn c_array_to_string(value: &[c_char]) -> Option<String> {
    let bytes = value
        .iter()
        .take_while(|value| **value != 0)
        .map(|value| *value as u8)
        .collect::<Vec<_>>();
    if bytes.is_empty() {
        None
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}
