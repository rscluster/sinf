use std::ffi::c_void;
use std::mem::{MaybeUninit, transmute};
use std::ptr::null;

mod types;

use self::types::*;

pub(crate) struct VulkanPci {
    pub(crate) domain: u32,
    pub(crate) bus: u32,
    pub(crate) device: u32,
    pub(crate) function: u32,
}

pub(crate) struct VulkanMemoryHeap {
    pub(crate) size: u64,
    pub(crate) device_local: bool,
}

pub(crate) struct VulkanDeviceInfo {
    pub(crate) pci: VulkanPci,
    pub(crate) name: Option<String>,
    pub(crate) heaps: Vec<VulkanMemoryHeap>,
    pub(crate) heap_usage: Option<Vec<u64>>,
}

// SAFETY: `VulkanLibrary` is only mutated through `&mut Gpus`, so a shared
// reference cannot call an externally synchronized Vulkan function. Moving it
// to another thread transfers exclusive ownership of the instance and library
// handle.
unsafe impl Send for VulkanLibrary {}
// SAFETY: See the `Send` impl above; shared access only reads cached GPU data.
unsafe impl Sync for VulkanLibrary {}

pub(crate) struct VulkanLibrary {
    lib_handle: *mut c_void,
    instance: VkInstance,
    destroy_instance: PfnVkDestroyInstance,
    enumerate_physical_devices: PfnVkEnumeratePhysicalDevices,
    get_physical_device_memory_properties: PfnVkGetPhysicalDeviceMemoryProperties,
    get_physical_device_properties_2_khr: PfnVkGetPhysicalDeviceProperties2KHR,
    get_physical_device_memory_properties_2: Option<PfnVkGetPhysicalDeviceMemoryProperties2KHR>,
}

impl VulkanLibrary {
    pub(crate) fn load() -> Option<Self> {
        let lib_name = c"libvulkan.so.1";
        // SAFETY: `lib_name` is a valid NUL-terminated string.
        unsafe {
            let lib_handle = libc::dlopen(lib_name.as_ptr(), libc::RTLD_NOW);
            if lib_handle.is_null() {
                sinf_debug!("Failed to load {lib_name:?}");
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
        unsafe {
            let create_instance = load_sym!(lib_handle, c"vkCreateInstance", PfnVkCreateInstance)?;
            let destroy_instance =
                load_sym!(lib_handle, c"vkDestroyInstance", PfnVkDestroyInstance)?;
            let enumerate_physical_devices = load_sym!(
                lib_handle,
                c"vkEnumeratePhysicalDevices",
                PfnVkEnumeratePhysicalDevices,
            )?;
            let get_physical_device_memory_properties = load_sym!(
                lib_handle,
                c"vkGetPhysicalDeviceMemoryProperties",
                PfnVkGetPhysicalDeviceMemoryProperties,
            )?;
            let get_instance_proc_addr = load_sym!(
                lib_handle,
                c"vkGetInstanceProcAddr",
                PfnVkGetInstanceProcAddr
            )?;

            let app_info = VkApplicationInfo {
                s_type: VK_STRUCTURE_TYPE_APPLICATION_INFO,
                p_next: null(),
                p_application_name: null(),
                application_version: 0,
                p_engine_name: null(),
                engine_version: 0,
                api_version: (1 << 22) | (1 << 12), // Vulkan 1.1.
            };

            // These extensions are required to query the PCI and "used memory" information.
            let mut extensions = vec![
                VK_KHR_GET_PHYSICAL_DEVICE_PROPERTIES_2_EXTENSION_NAME.as_ptr(),
                VK_EXT_MEMORY_BUDGET_EXTENSION_NAME.as_ptr(),
            ];

            let instance =
                try_create_instance(create_instance, &extensions, &app_info).or_else(|| {
                    // Retry without the "used memory" extension.
                    extensions.pop();
                    try_create_instance(create_instance, &extensions, &app_info)
                })?;

            let ext_fn_name = c"vkGetPhysicalDeviceProperties2KHR";
            let get_physical_device_properties_2_khr_ptr =
                get_instance_proc_addr(instance, ext_fn_name.as_ptr());

            if get_physical_device_properties_2_khr_ptr.is_null() {
                sinf_debug!("Extension function {ext_fn_name:?} not available");
                destroy_instance(instance, null());
                return None;
            }

            let ext_fn_name = c"vkGetPhysicalDeviceMemoryProperties2KHR";
            let get_physical_device_memory_properties_2 =
                get_instance_proc_addr(instance, ext_fn_name.as_ptr());
            let get_physical_device_memory_properties_2 = if get_physical_device_memory_properties_2
                .is_null()
            {
                None
            } else {
                Some(transmute::<
                    *mut c_void,
                    PfnVkGetPhysicalDeviceMemoryProperties2KHR,
                >(get_physical_device_memory_properties_2))
            };

            Some(Self {
                lib_handle,
                instance,
                destroy_instance,
                enumerate_physical_devices,
                get_physical_device_memory_properties,
                get_physical_device_properties_2_khr: transmute::<
                    *mut c_void,
                    PfnVkGetPhysicalDeviceProperties2KHR,
                >(
                    get_physical_device_properties_2_khr_ptr
                ),
                get_physical_device_memory_properties_2,
            })
        }
    }

    pub(crate) fn devices(&self) -> Vec<VulkanDeviceInfo> {
        let mut output = Vec::new();
        // SAFETY: all Vulkan calls use an instance and function pointers owned
        // by `self`, and every structure passed to them is valid for the call.
        unsafe {
            let mut device_count: u32 = 0;
            if (self.enumerate_physical_devices)(
                self.instance,
                &mut device_count,
                std::ptr::null_mut(),
            ) != VK_SUCCESS
                || device_count == 0
            {
                return output;
            }
            let mut devices = vec![std::ptr::null_mut(); device_count as usize];
            if (self.enumerate_physical_devices)(
                self.instance,
                &mut device_count,
                devices.as_mut_ptr(),
            ) != VK_SUCCESS
            {
                return output;
            }

            for device in devices {
                let mut pci_properties = VkPhysicalDevicePCIBusInfoPropertiesEXT {
                    s_type: VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PCI_BUS_INFO_PROPERTIES_EXT,
                    p_next: std::ptr::null_mut(),
                    pci_domain: 0,
                    pci_bus: 0,
                    pci_device: 0,
                    pci_function: 0,
                };

                let mut props2 = VkPhysicalDeviceProperties2 {
                    s_type: VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2,
                    p_next: &mut pci_properties as *mut _ as *mut c_void,
                    properties: std::mem::zeroed(),
                };

                (self.get_physical_device_properties_2_khr)(device, &mut props2);

                let pci = VulkanPci {
                    domain: pci_properties.pci_domain,
                    bus: pci_properties.pci_bus,
                    device: pci_properties.pci_device,
                    function: pci_properties.pci_function,
                };
                let name = c_array_to_string(&props2.properties.device_name);

                let (heaps, heap_usage) = if let Some(get_physical_device_memory_properties_2) =
                    self.get_physical_device_memory_properties_2
                {
                    let mut budget_properties = VkPhysicalDeviceMemoryBudgetPropertiesEXT {
                        s_type: VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT,
                        p_next: std::ptr::null_mut(),
                        heap_budget: [0; VK_MAX_MEMORY_HEAPS],
                        heap_usage: [0; VK_MAX_MEMORY_HEAPS],
                    };
                    let mut mem_props2 = VkPhysicalDeviceMemoryProperties2 {
                        s_type: VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_PROPERTIES_2,
                        p_next: &mut budget_properties as *mut _ as *mut c_void,
                        memory_properties: std::mem::zeroed(),
                    };
                    get_physical_device_memory_properties_2(device, &mut mem_props2);
                    let heap_count = (mem_props2.memory_properties.memory_heap_count as usize)
                        .min(VK_MAX_MEMORY_HEAPS);
                    let heaps = (0..heap_count)
                        .map(|index| {
                            let heap = &mem_props2.memory_properties.memory_heaps[index];
                            VulkanMemoryHeap {
                                size: heap.size,
                                device_local: (heap.flags & VK_MEMORY_HEAP_DEVICE_LOCAL_BIT) != 0,
                            }
                        })
                        .collect();
                    let usage = (0..heap_count)
                        .map(|index| budget_properties.heap_usage[index])
                        .collect();
                    (heaps, Some(usage))
                } else {
                    let mut mem_props = MaybeUninit::<VkPhysicalDeviceMemoryProperties>::uninit();
                    (self.get_physical_device_memory_properties)(device, mem_props.as_mut_ptr());
                    let mem_props = mem_props.assume_init();
                    let heap_count =
                        (mem_props.memory_heap_count as usize).min(VK_MAX_MEMORY_HEAPS);
                    let heaps = (0..heap_count)
                        .map(|index| {
                            let heap = &mem_props.memory_heaps[index];
                            VulkanMemoryHeap {
                                size: heap.size,
                                device_local: (heap.flags & VK_MEMORY_HEAP_DEVICE_LOCAL_BIT) != 0,
                            }
                        })
                        .collect();
                    (heaps, None)
                };

                output.push(VulkanDeviceInfo {
                    pci,
                    name,
                    heaps,
                    heap_usage,
                });
            }
        }
        output
    }
}

impl Drop for VulkanLibrary {
    fn drop(&mut self) {
        // SAFETY: the instance and library handle are owned by `self`.
        unsafe {
            (self.destroy_instance)(self.instance, null());
            libc::dlclose(self.lib_handle);
        }
    }
}

fn try_create_instance(
    create_instance: PfnVkCreateInstance,
    extensions: &[*const std::ffi::c_char],
    app_info: &VkApplicationInfo,
) -> Option<VkInstance> {
    let mut instance: VkInstance = std::ptr::null_mut();
    let create_info = VkInstanceCreateInfo {
        s_type: 1,
        p_next: null(),
        flags: 0,
        p_application_info: app_info,
        enabled_layer_count: 0,
        pp_enabled_layer_names: null(),
        enabled_extension_count: extensions.len() as _,
        pp_enabled_extension_names: extensions.as_ptr(),
    };
    // SAFETY: the instance creation info and function pointer are valid for the call.
    let res = unsafe { create_instance(&create_info, null(), &mut instance) };
    if res != VK_SUCCESS {
        sinf_debug!("vkCreateInstance failed: {res}");
        None
    } else {
        Some(instance)
    }
}

fn c_array_to_string(value: &[std::ffi::c_char]) -> Option<String> {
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
