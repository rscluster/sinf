use crate::sys::ffi::gpu::vulkan::VulkanLibrary;
use crate::{Gpu, PCI};

pub(crate) struct Vulkan {
    library: VulkanLibrary,
}

impl Vulkan {
    pub(crate) fn load() -> Option<Self> {
        VulkanLibrary::load().map(|library| Self { library })
    }

    pub(crate) fn get_vulkan_info(&self, gpus: &mut [Gpu]) {
        for device in self.library.devices() {
            let pci = PCI {
                domain: device.pci.domain,
                bus: device.pci.bus,
                device: device.pci.device,
                function: device.pci.function,
            };

            // Discover no new GPUs here; only add extra information to existing ones.
            let Some(gpu) = gpus
                .iter_mut()
                .find(|gpu| !gpu.inner.updated && gpu.inner.pci == pci)
            else {
                continue;
            };

            if gpu.inner.model.is_none() {
                gpu.inner.model = device.name;
            }

            let mut total_memory: u64 = 0;
            let mut used_memory: u64 = 0;
            let mut found_vram = false;
            for (index, heap) in device.heaps.iter().enumerate() {
                // Embedded GPUs do not always have their own memory and instead use the system's.
                if !heap.device_local {
                    continue;
                }
                found_vram = true;
                total_memory = total_memory.saturating_add(heap.size);
                if let Some(usage) = device
                    .heap_usage
                    .as_ref()
                    .and_then(|usage| usage.get(index))
                {
                    used_memory = used_memory.saturating_add(*usage);
                }
            }
            if found_vram {
                gpu.inner.total_memory = Some(total_memory);
                if device.heap_usage.is_some() {
                    gpu.inner.used_memory = Some(used_memory);
                }
            } else {
                gpu.inner.total_memory = None;
                gpu.inner.used_memory = None;
            }
            gpu.inner.updated = true;
        }
    }
}
