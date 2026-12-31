use crate::{Gpu, GpusInner};

/// Information about a GPU.
#[doc = include_str!("../../docs/snippets/gpu.md")]
pub struct Gpus {
    pub(crate) inner: GpusInner,
}

impl Gpus {
    /// Creates an empty [`Gpus`][crate::Gpus].
    pub fn new() -> Result<Self, crate::Error> {
        Ok(Self {
            inner: GpusInner::new()?,
        })
    }

    impl_new_with_refreshed_list!(Gpus, false);

    /// Creates a [`Gpus`] with only PCI/vendor model names populated: Linux and
    /// Android skip NVML/Vulkan, Windows enumerates DXGI without the PDH query.
    pub fn new_with_refreshed_names() -> Result<Self, crate::Error> {
        cfg_select! {
            any(target_os = "linux", target_os = "android", target_os = "windows") => {
                Ok(Self {
                    inner: GpusInner::new_with_names()?,
                })
            }
            _ => Self::new_with_refreshed_list(),
        }
    }

    /// Creates a [`Gpus`] with vendor/model names and vendor data that does
    /// not require Vulkan.
    ///
    /// On Linux and Android this combines PCI/vendor/model names with AMD
    /// sysfs data and NVIDIA NVML data when available; GPUs that would need
    /// Vulkan keep their name but leave usage and memory as `None`. Other
    /// backends fall back to [`Gpus::new_with_refreshed_list`].
    pub fn new_with_refreshed_list_without_vulkan() -> Result<Self, crate::Error> {
        cfg_select! {
            any(target_os = "linux", target_os = "android") => {
                Ok(Self {
                    inner: GpusInner::new_without_vulkan()?,
                })
            }
            _ => Self::new_with_refreshed_list(),
        }
    }

    /// Refreshes the GPU list.
    pub fn refresh(&mut self, remove_not_listed_gpus: bool) {
        self.inner.refresh();
        if remove_not_listed_gpus {
            self.inner.gpus.retain_mut(|c| {
                if !c.inner.updated {
                    return false;
                }
                c.inner.updated = false;
                true
            });
        } else {
            for gpu in &mut self.inner.gpus {
                gpu.inner.updated = false;
            }
        }
    }
}

impl_collection_field!(Gpus, Gpu, inner.gpus);

impl From<Gpus> for Vec<Gpu> {
    fn from(mut gpus: Gpus) -> Self {
        // Required because `Gpus` implements `Drop` on Windows.
        std::mem::take(&mut gpus.inner.gpus)
    }
}
