use std::ffi::{c_char, c_void};

use super::instance::*;

#[repr(C)]
#[allow(non_snake_case)]
pub(crate) struct VkPhysicalDeviceLimits {
    pub(crate) maxImageDimension1D: u32,
    pub(crate) maxImageDimension2D: u32,
    pub(crate) maxImageDimension3D: u32,
    pub(crate) maxImageDimensionCube: u32,
    pub(crate) maxImageArrayLayers: u32,
    pub(crate) maxTexelBufferElements: u32,
    pub(crate) maxUniformBufferRange: u32,
    pub(crate) maxStorageBufferRange: u32,
    pub(crate) maxPushConstantsSize: u32,
    pub(crate) maxMemoryAllocationCount: u32,
    pub(crate) maxSamplerAllocationCount: u32,
    pub(crate) bufferImageGranularity: VkDeviceSize,
    pub(crate) sparseAddressSpaceSize: VkDeviceSize,
    pub(crate) maxBoundDescriptorSets: u32,
    pub(crate) maxPerStageDescriptorSamplers: u32,
    pub(crate) maxPerStageDescriptorUniformBuffers: u32,
    pub(crate) maxPerStageDescriptorStorageBuffers: u32,
    pub(crate) maxPerStageDescriptorSampledImages: u32,
    pub(crate) maxPerStageDescriptorStorageImages: u32,
    pub(crate) maxPerStageDescriptorInputAttachments: u32,
    pub(crate) maxPerStageResources: u32,
    pub(crate) maxDescriptorSetSamplers: u32,
    pub(crate) maxDescriptorSetUniformBuffers: u32,
    pub(crate) maxDescriptorSetUniformBuffersDynamic: u32,
    pub(crate) maxDescriptorSetStorageBuffers: u32,
    pub(crate) maxDescriptorSetStorageBuffersDynamic: u32,
    pub(crate) maxDescriptorSetSampledImages: u32,
    pub(crate) maxDescriptorSetStorageImages: u32,
    pub(crate) maxDescriptorSetInputAttachments: u32,
    pub(crate) maxVertexInputAttributes: u32,
    pub(crate) maxVertexInputBindings: u32,
    pub(crate) maxVertexInputAttributeOffset: u32,
    pub(crate) maxVertexInputBindingStride: u32,
    pub(crate) maxVertexOutputComponents: u32,
    pub(crate) maxTessellationGenerationLevel: u32,
    pub(crate) maxTessellationPatchSize: u32,
    pub(crate) maxTessellationControlPerVertexInputComponents: u32,
    pub(crate) maxTessellationControlPerVertexOutputComponents: u32,
    pub(crate) maxTessellationControlPerPatchOutputComponents: u32,
    pub(crate) maxTessellationControlTotalOutputComponents: u32,
    pub(crate) maxTessellationEvaluationInputComponents: u32,
    pub(crate) maxTessellationEvaluationOutputComponents: u32,
    pub(crate) maxGeometryShaderInvocations: u32,
    pub(crate) maxGeometryInputComponents: u32,
    pub(crate) maxGeometryOutputComponents: u32,
    pub(crate) maxGeometryOutputVertices: u32,
    pub(crate) maxGeometryTotalOutputComponents: u32,
    pub(crate) maxFragmentInputComponents: u32,
    pub(crate) maxFragmentOutputAttachments: u32,
    pub(crate) maxFragmentDualSrcAttachments: u32,
    pub(crate) maxFragmentCombinedOutputResources: u32,
    pub(crate) maxComputeSharedMemorySize: u32,
    pub(crate) maxComputeWorkGroupCount: [u32; 3],
    pub(crate) maxComputeWorkGroupInvocations: u32,
    pub(crate) maxComputeWorkGroupSize: [u32; 3],
    pub(crate) subPixelPrecisionBits: u32,
    pub(crate) subTexelPrecisionBits: u32,
    pub(crate) mipmapPrecisionBits: u32,
    pub(crate) maxDrawIndexedIndexValue: u32,
    pub(crate) maxDrawIndirectCount: u32,
    pub(crate) maxSamplerLodBias: f32,
    pub(crate) maxSamplerAnisotropy: f32,
    pub(crate) maxViewports: u32,
    pub(crate) maxViewportDimensions: [u32; 2],
    pub(crate) viewportBoundsRange: [f32; 2],
    pub(crate) viewportSubPixelBits: u32,
    pub(crate) minMemoryMapAlignment: usize,
    pub(crate) minTexelBufferOffsetAlignment: VkDeviceSize,
    pub(crate) minUniformBufferOffsetAlignment: VkDeviceSize,
    pub(crate) minStorageBufferOffsetAlignment: VkDeviceSize,
    pub(crate) minTexelOffset: i32,
    pub(crate) maxTexelOffset: u32,
    pub(crate) minTexelGatherOffset: i32,
    pub(crate) maxTexelGatherOffset: u32,
    pub(crate) minInterpolationOffset: f32,
    pub(crate) maxInterpolationOffset: f32,
    pub(crate) subPixelInterpolationOffsetBits: u32,
    pub(crate) maxFramebufferWidth: u32,
    pub(crate) maxFramebufferHeight: u32,
    pub(crate) maxFramebufferLayers: u32,
    pub(crate) framebufferColorSampleCounts: VkSampleCountFlags,
    pub(crate) framebufferDepthSampleCounts: VkSampleCountFlags,
    pub(crate) framebufferStencilSampleCounts: VkSampleCountFlags,
    pub(crate) framebufferNoAttachmentsSampleCounts: VkSampleCountFlags,
    pub(crate) maxColorAttachments: u32,
    pub(crate) sampledImageColorSampleCounts: VkSampleCountFlags,
    pub(crate) sampledImageIntegerSampleCounts: VkSampleCountFlags,
    pub(crate) sampledImageDepthSampleCounts: VkSampleCountFlags,
    pub(crate) sampledImageStencilSampleCounts: VkSampleCountFlags,
    pub(crate) storageImageSampleCounts: VkSampleCountFlags,
    pub(crate) maxSampleMaskWords: u32,
    pub(crate) timestampComputeAndGraphics: u32,
    pub(crate) timestampPeriod: f32,
    pub(crate) maxClipDistances: u32,
    pub(crate) maxCullDistances: u32,
    pub(crate) maxCombinedClipAndCullDistances: u32,
    pub(crate) discreteQueuePriorities: u32,
    pub(crate) pointSizeRange: [f32; 2],
    pub(crate) lineWidthRange: [f32; 2],
    pub(crate) pointSizeGranularity: f32,
    pub(crate) lineWidthGranularity: f32,
    pub(crate) strictLines: u32,
    pub(crate) standardSampleLocations: u32,
    pub(crate) optimalBufferCopyOffsetAlignment: VkDeviceSize,
    pub(crate) optimalBufferCopyRowPitchAlignment: VkDeviceSize,
    pub(crate) nonCoherentAtomSize: VkDeviceSize,
}

#[repr(C)]
#[allow(non_snake_case)]
pub(crate) struct VkPhysicalDeviceSparseProperties {
    pub(crate) residency_standard_2D_block_shape: u32,
    pub(crate) residency_standard_2D_multisample_block_shape: u32,
    pub(crate) residency_standard_3D_block_shape: u32,
    pub(crate) residency_aligned_mip_size: u32,
    pub(crate) residency_non_resident_strict: u32,
}

#[repr(C)]
pub(crate) struct VkPhysicalDeviceProperties {
    pub(crate) api_version: u32,
    pub(crate) driver_version: u32,
    pub(crate) vendor_id: u32,
    pub(crate) device_id: u32,
    pub(crate) device_type: u32,
    pub(crate) device_name: [c_char; VK_MAX_PHYSICAL_DEVICE_NAME_SIZE],
    pub(crate) pipeline_cache_uuid: [u8; VK_UUID_SIZE],
    pub(crate) limits: VkPhysicalDeviceLimits,
    pub(crate) sparse_properties: VkPhysicalDeviceSparseProperties,
}

#[repr(C)]
pub(crate) struct VkPhysicalDeviceProperties2 {
    pub(crate) s_type: i32,
    pub(crate) p_next: *mut c_void,
    pub(crate) properties: VkPhysicalDeviceProperties,
}

#[repr(C)]
pub(crate) struct VkPhysicalDevicePCIBusInfoPropertiesEXT {
    pub(crate) s_type: i32,
    pub(crate) p_next: *mut c_void,
    pub(crate) pci_domain: u32,
    pub(crate) pci_bus: u32,
    pub(crate) pci_device: u32,
    pub(crate) pci_function: u32,
}

#[repr(C)]
pub(crate) struct VkMemoryHeap {
    pub(crate) size: VkDeviceSize,
    pub(crate) flags: VkFlags,
}

#[repr(C)]
pub(crate) struct VkMemoryType {
    pub(crate) property_flags: VkFlags,
    pub(crate) heap_index: u32,
}

#[repr(C)]
pub(crate) struct VkPhysicalDeviceMemoryProperties {
    pub(crate) memory_type_count: u32,
    pub(crate) memory_types: [VkMemoryType; VK_MAX_MEMORY_TYPES],
    pub(crate) memory_heap_count: u32,
    pub(crate) memory_heaps: [VkMemoryHeap; VK_MAX_MEMORY_HEAPS],
}

#[repr(C)]
pub(crate) struct VkPhysicalDeviceMemoryBudgetPropertiesEXT {
    pub(crate) s_type: i32,
    pub(crate) p_next: *mut c_void,
    pub(crate) heap_budget: [VkDeviceSize; VK_MAX_MEMORY_HEAPS],
    pub(crate) heap_usage: [VkDeviceSize; VK_MAX_MEMORY_HEAPS],
}

#[repr(C)]
pub(crate) struct VkPhysicalDeviceMemoryProperties2 {
    pub(crate) s_type: i32,
    pub(crate) p_next: *mut c_void,
    pub(crate) memory_properties: VkPhysicalDeviceMemoryProperties,
}

pub(crate) type PfnVkCreateInstance = unsafe extern "system" fn(
    *const VkInstanceCreateInfo,
    *const c_void,
    *mut VkInstance,
) -> VkResult;
pub(crate) type PfnVkDestroyInstance = unsafe extern "system" fn(VkInstance, *const c_void);
pub(crate) type PfnVkEnumeratePhysicalDevices =
    unsafe extern "system" fn(VkInstance, *mut u32, *mut VkPhysicalDevice) -> VkResult;
pub(crate) type PfnVkGetPhysicalDeviceMemoryProperties =
    unsafe extern "system" fn(VkPhysicalDevice, *mut VkPhysicalDeviceMemoryProperties);
pub(crate) type PfnVkGetInstanceProcAddr =
    unsafe extern "system" fn(VkInstance, *const c_char) -> *mut c_void;

// Extension to query PCI.
pub(crate) type PfnVkGetPhysicalDeviceProperties2KHR =
    unsafe extern "system" fn(VkPhysicalDevice, *mut VkPhysicalDeviceProperties2);
// Extension to query used VRAM.
pub(crate) type PfnVkGetPhysicalDeviceMemoryProperties2KHR =
    unsafe extern "system" fn(VkPhysicalDevice, *mut VkPhysicalDeviceMemoryProperties2);
