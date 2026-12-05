use std::collections::HashMap;

use crate::sys::ffi::gpu::{
    AdapterLuid, GpuUtilizationQuery, UtilizationItem, adapter_address, dxgi_adapters,
    pci_addresses,
};
use crate::{Gpu, PCI};

pub(crate) struct GpuInner {
    total_memory: Option<u64>,
    used_memory: Option<u64>,
    usage: Option<f32>,
    model: Option<String>,
    vendor: Option<String>,
    pci: PCI,
    pub(crate) updated: bool,
    luid: AdapterLuid,
}

impl GpuInner {
    pub(crate) fn pci(&self) -> &PCI {
        &self.pci
    }
    pub(crate) fn vendor(&self) -> Option<&str> {
        self.vendor.as_deref()
    }
    pub(crate) fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
    pub(crate) fn usage(&self) -> Option<f32> {
        self.usage
    }
    pub(crate) fn total_memory(&self) -> Option<u64> {
        self.total_memory
    }
    pub(crate) fn used_memory(&self) -> Option<u64> {
        self.used_memory
    }
}

pub(crate) struct GpusInner {
    pub(crate) gpus: Vec<Gpu>,
    query: Option<GpuUtilizationQuery>,
}

impl GpusInner {
    pub(crate) fn new() -> Result<Self, crate::Error> {
        Ok(Self {
            gpus: Vec::new(),
            query: GpuUtilizationQuery::new(),
        })
    }

    pub(crate) fn refresh(&mut self) {
        let adapters = dxgi_adapters();
        let mut pcis = None;

        for desc in adapters {
            let gpu = match self.gpus.iter_mut().find(|gpu| gpu.inner.luid == desc.luid) {
                Some(gpu) => {
                    gpu.inner.updated = true;
                    &mut gpu.inner
                }
                None => {
                    if pcis.is_none() {
                        pcis = pci_addresses();
                    }
                    if let Some(ref pcis) = pcis
                        && let Some(addr) = adapter_address(desc.luid)
                        // The `addr` information is not used directly because it may report a "fake" GPU; the PCI list provides the filtering.
                        && let Some(pci) = pcis.iter().find(|pci| {
                            pci.bus == addr.bus
                                && pci.device == addr.device
                                && pci.function == addr.function
                        })
                    {
                        let gpu = GpuInner {
                            pci: PCI {
                                domain: 0,
                                bus: pci.bus,
                                device: pci.device,
                                function: pci.function,
                            },
                            vendor: crate::gpu::gpu_vendor_name(desc.vendor_id)
                                .map(|v| v.to_owned()),
                            model: Some(desc.description),
                            total_memory: None,
                            used_memory: None,
                            usage: None,
                            updated: true,
                            luid: desc.luid,
                        };
                        self.gpus.push(Gpu { inner: gpu });
                        &mut self.gpus.last_mut().unwrap().inner
                    } else {
                        continue;
                    }
                }
            };

            gpu.total_memory = Some(desc.dedicated_video_memory);

            if let Some(current_usage) = desc.current_usage {
                gpu.used_memory = Some(current_usage);
            }
        }

        // Query the usage percentage of each GPU, when available.
        if let Some(query) = &self.query
            && self.gpus.iter().any(|gpu| gpu.inner.updated)
        {
            query.refresh();
            let util = utilization_by_luid(query.utilization_items());
            for gpu in self.gpus.iter_mut().filter(|gpu| gpu.inner.updated) {
                gpu.inner.usage = util
                    .get(&(gpu.inner.luid.high, gpu.inner.luid.low))
                    .copied();
            }
        }
    }
}

fn parse_luid(name: &str) -> Option<(i32, u32)> {
    let pos = name.find("luid_0x")?;
    let s = &name[pos + 7..];

    let mut parts = s.split('_');

    let high_hex = parts.next().unwrap_or("0");
    let low_hex = parts
        .next()
        .and_then(|s| s.strip_prefix("0x"))
        .unwrap_or("0");

    if let (Ok(high), Ok(low)) = (
        u32::from_str_radix(high_hex, 16),
        u32::from_str_radix(low_hex, 16),
    ) {
        Some((high as i32, low))
    } else {
        None
    }
}

fn utilization_by_luid(items: Vec<UtilizationItem>) -> HashMap<(i32, u32), f32> {
    let mut result = HashMap::new();
    for item in items {
        if let Some(key) = parse_luid(&item.name) {
            *result.entry(key).or_insert(0.0) += item.value;
        }
    }
    result
}
