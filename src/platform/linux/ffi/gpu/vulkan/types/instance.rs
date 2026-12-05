use std::ffi::{CStr, c_char, c_void};

pub(crate) type VkFlags = u32;
pub(crate) type VkResult = i32;
pub(crate) type VkDeviceSize = u64;
pub(crate) type VkSampleCountFlags = VkFlags;

pub(crate) const VK_SUCCESS: VkResult = 0;
pub(crate) const VK_MAX_PHYSICAL_DEVICE_NAME_SIZE: usize = 256;
pub(crate) const VK_UUID_SIZE: usize = 16;
pub(crate) const VK_MAX_MEMORY_HEAPS: usize = 16;
pub(crate) const VK_MAX_MEMORY_TYPES: usize = 32;

pub(crate) const VK_MEMORY_HEAP_DEVICE_LOCAL_BIT: u32 = 0x00000001;

pub(crate) const VK_STRUCTURE_TYPE_APPLICATION_INFO: u32 = 0;

pub(crate) const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2: i32 = 1000059001;
pub(crate) const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_PROPERTIES_2: i32 = 1000059006;
pub(crate) const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PCI_BUS_INFO_PROPERTIES_EXT: i32 = 1000212000;
pub(crate) const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT: i32 = 1000237000;

pub(crate) const VK_KHR_GET_PHYSICAL_DEVICE_PROPERTIES_2_EXTENSION_NAME: &CStr =
    c"VK_KHR_get_physical_device_properties2";
pub(crate) const VK_EXT_MEMORY_BUDGET_EXTENSION_NAME: &CStr = c"VK_EXT_memory_budget";

pub(crate) type VkInstance = *mut c_void;
pub(crate) type VkPhysicalDevice = *mut c_void;

#[repr(C)]
pub(crate) struct VkApplicationInfo {
    pub(crate) s_type: u32,
    pub(crate) p_next: *const c_void,
    pub(crate) p_application_name: *const c_char,
    pub(crate) application_version: u32,
    pub(crate) p_engine_name: *const c_char,
    pub(crate) engine_version: u32,
    pub(crate) api_version: u32,
}

#[repr(C)]
pub(crate) struct VkInstanceCreateInfo {
    pub(crate) s_type: u32,
    pub(crate) p_next: *const c_void,
    pub(crate) flags: VkFlags,
    pub(crate) p_application_info: *const VkApplicationInfo,
    pub(crate) enabled_layer_count: u32,
    pub(crate) pp_enabled_layer_names: *const *const c_char,
    pub(crate) enabled_extension_count: u32,
    pub(crate) pp_enabled_extension_names: *const *const c_char,
}
