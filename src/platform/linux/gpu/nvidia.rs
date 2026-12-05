use super::*;

use crate::sys::ffi::gpu::nvidia::NvmlLibrary;

pub(crate) struct NvmlLib {
    library: NvmlLibrary,
}

impl NvmlLib {
    pub(crate) fn load() -> Option<Self> {
        NvmlLibrary::load().map(|library| Self { library })
    }

    pub(crate) fn get_nvidia_gpus(&self, gpus: &mut Vec<Gpu>) {
        for device in self.library.devices() {
            let Ok(pci) = device.bus_id.parse::<PCI>() else {
                continue;
            };

            let gpu = match gpus
                .iter_mut()
                .find(|gpu| !gpu.inner.updated && gpu.inner.pci == pci)
            {
                Some(gpu) => &mut gpu.inner,
                None => {
                    let gpu = GpuInner::new(pci, "NVIDIA Corporation", device.name.as_ref());
                    gpus.push(Gpu { inner: gpu });
                    &mut gpus.last_mut().unwrap().inner
                }
            };

            if let Some(utilization_gpu) = device.utilization_gpu {
                gpu.usage = Some(utilization_gpu as f32);
            }
            if let (Some(total), Some(used)) = (device.memory_total, device.memory_used) {
                gpu.total_memory = Some(total);
                gpu.used_memory = Some(used);
            }
            gpu.updated = true;
        }
    }
}
