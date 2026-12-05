use objc2_core_foundation::CFString;
use objc2_io_kit::kIOServicePlane;

use crate::sys::ffi::gpu;
use crate::sys::ffi::io_kit;
use crate::{Gpu, PCI};

mod inner;
mod pci;
#[cfg(test)]
mod tests;

pub(crate) use self::inner::GpuInner;
use self::pci::parse_pcidebug;

pub(crate) struct GpusInner {
    pub(crate) gpus: Vec<Gpu>,
}

impl GpusInner {
    pub(crate) fn new() -> Result<Self, crate::Error> {
        Ok(Self { gpus: Vec::new() })
    }

    pub(crate) fn refresh(&mut self) {
        let Some(iterator) = io_kit::matching_services(c"IOAccelerator") else {
            sinf_debug!("Failed to create IOAccelerator matching dictionary");
            return;
        };

        let model_key = CFString::from_str("model");
        let vendor_id_key = CFString::from_str("vendor-id");
        let class_code_key = CFString::from_str("class-code");
        let pcidebug_key = CFString::from_str("pcidebug");
        let perf_key = CFString::from_str("PerformanceStatistics");

        for accelerator in iterator {
            let Some(device) = accelerator.parent(kIOServicePlane) else {
                continue;
            };

            // M-series GPUs do not use PCI.
            let is_m_series = if device.conforms_to(c"AppleARMIODevice") {
                true
            } else if device.conforms_to(c"IOPCIDevice")
                && gpu::is_gpu_device(&device, &class_code_key)
            {
                false
            } else {
                continue;
            };

            let pci = if is_m_series {
                // This fake PCI address is for identification only.
                PCI {
                    domain: 0xffffffff,
                    bus: 0xff,
                    device: 0xff,
                    function: 0xff,
                }
            } else if let Some(pci) = device
                .property(&pcidebug_key)
                .and_then(|property| property.downcast::<CFString>().ok())
                .and_then(|property| parse_pcidebug(&property.to_string()))
            {
                pci
            } else {
                continue;
            };

            let gpu = match self.gpus.iter_mut().find(|g| g.inner.pci == pci) {
                Some(g) => {
                    g.inner.updated = true;
                    &mut g.inner
                }
                None => {
                    self.gpus.push(Gpu {
                        inner: GpuInner {
                            pci,
                            model: None,
                            vendor: None,
                            usage: None,
                            updated: true,
                        },
                    });
                    &mut self.gpus.last_mut().unwrap().inner
                }
            };

            if gpu.model.is_none()
                && let Some(model) = accelerator
                    .property(&model_key)
                    .and_then(|property| property.downcast::<CFString>().ok())
            {
                gpu.model = Some(model.to_string());
            }

            if gpu.vendor.is_none()
                && let Some(vendor_id) = gpu::property_u32(&accelerator, &vendor_id_key, 0)
            {
                gpu.vendor = crate::gpu::gpu_vendor_name(vendor_id).map(str::to_owned);
            }

            if let Some(usage) = accelerator.property(&perf_key)
                && let Some(usage) =
                    gpu::dictionary_number(&usage, &CFString::from_str("Device Utilization %"))
                        .or_else(|| {
                            gpu::dictionary_number(
                                &usage,
                                &CFString::from_str("Device Utilization"),
                            )
                        })
            {
                gpu.usage = Some(usage as f32);
            }
        }
    }
}
