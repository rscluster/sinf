use std::mem::{MaybeUninit, size_of, zeroed};

use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTERADDRESS, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERADDRESS,
};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_PRESENT, GUID_DEVCLASS_DISPLAY, HDEVINFO, SETUP_DI_REGISTRY_PROPERTY, SP_DEVINFO_DATA,
    SPDRP_ADDRESS, SPDRP_BUSNUMBER, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
    IDXGIAdapter3, IDXGIFactory6,
};
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PdhRemoveCounter,
};
use windows::core::{Interface, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct AdapterLuid {
    pub(crate) high: i32,
    pub(crate) low: u32,
}

impl AdapterLuid {
    fn from_luid(luid: LUID) -> Self {
        Self {
            high: luid.HighPart,
            low: luid.LowPart,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PciAddress {
    pub(crate) bus: u32,
    pub(crate) device: u32,
    pub(crate) function: u32,
}

pub(crate) struct AdapterInfo {
    pub(crate) luid: AdapterLuid,
    pub(crate) vendor_id: u32,
    pub(crate) description: String,
    pub(crate) dedicated_video_memory: u64,
    pub(crate) current_usage: Option<u64>,
}

pub(crate) struct UtilizationItem {
    pub(crate) name: String,
    pub(crate) value: f32,
}

struct LUIDAdapter(D3DKMT_OPENADAPTERFROMLUID);

impl LUIDAdapter {
    unsafe fn new(luid: LUID) -> Option<Self> {
        let mut adapter = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: luid,
            hAdapter: 0,
        };

        unsafe {
            if D3DKMTOpenAdapterFromLuid(&mut adapter).is_ok() {
                Some(Self(adapter))
            } else {
                None
            }
        }
    }

    unsafe fn query(self) -> Option<D3DKMT_ADAPTERADDRESS> {
        let mut address = D3DKMT_ADAPTERADDRESS::default();

        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.0.hAdapter,
            Type: KMTQAITYPE_ADAPTERADDRESS,
            pPrivateDriverData: &mut address as *mut _ as _,
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTERADDRESS>() as u32,
        };

        unsafe {
            if D3DKMTQueryAdapterInfo(&mut query).is_ok() {
                Some(address)
            } else {
                None
            }
        }
    }
}

impl Drop for LUIDAdapter {
    fn drop(&mut self) {
        unsafe {
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
                hAdapter: self.0.hAdapter,
            });
        }
    }
}

struct ClassDevs(HDEVINFO);

impl ClassDevs {
    unsafe fn new() -> Option<Self> {
        unsafe {
            if let Ok(ret) =
                SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_DISPLAY), None, None, DIGCF_PRESENT)
                && !ret.is_invalid()
            {
                Some(Self(ret))
            } else {
                None
            }
        }
    }
}

impl Drop for ClassDevs {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|x| *x == 0).unwrap_or(buf.len());

    String::from_utf16_lossy(&buf[..len])
}

unsafe fn get_u32_property(
    h_dev_info: HDEVINFO,
    dev_info_data: &SP_DEVINFO_DATA,
    key: SETUP_DI_REGISTRY_PROPERTY,
) -> Option<u32> {
    let mut required = std::mem::size_of::<u32>() as u32;
    let mut value = [0u8; std::mem::size_of::<u32>()];

    unsafe {
        if SetupDiGetDeviceRegistryPropertyW(
            h_dev_info,
            dev_info_data,
            key,
            None,
            Some(&mut value),
            Some(&mut required),
        )
        .is_ok()
        {
            Some(u32::from_ne_bytes(value))
        } else {
            None
        }
    }
}

pub(crate) fn pci_addresses() -> Option<Vec<PciAddress>> {
    unsafe {
        let dev_info_set = ClassDevs::new()?;

        let mut dev_info_data: SP_DEVINFO_DATA = zeroed();
        dev_info_data.cbSize = size_of::<SP_DEVINFO_DATA>() as _;
        let mut index = 0;
        let mut pcis = Vec::new();

        while SetupDiEnumDeviceInfo(dev_info_set.0, index, &mut dev_info_data).is_ok() {
            index += 1;

            let bus =
                get_u32_property(dev_info_set.0, &dev_info_data, SPDRP_BUSNUMBER).unwrap_or(0);
            let address =
                get_u32_property(dev_info_set.0, &dev_info_data, SPDRP_ADDRESS).unwrap_or(0);
            // High 16 bits hold the device number; low 16 bits hold the function number.
            let device = (address >> 16) & 0xFFFF;
            let function = address & 0xFFFF;

            pcis.push(PciAddress {
                bus,
                device,
                function,
            });
        }

        Some(pcis)
    }
}

pub(crate) fn dxgi_adapters() -> Vec<AdapterInfo> {
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory6>() else {
            return Vec::new();
        };

        let mut adapters = Vec::new();
        let mut index = 0;
        while let Ok(adapter) = factory.EnumAdapters1(index) {
            index += 1;

            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };

            let current_usage = if let Ok(adapter3) = adapter.cast::<IDXGIAdapter3>() {
                let mut mem = MaybeUninit::<DXGI_QUERY_VIDEO_MEMORY_INFO>::uninit();
                if adapter3
                    .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, mem.as_mut_ptr())
                    .is_ok()
                {
                    let mem = mem.assume_init();
                    Some(mem.CurrentUsage)
                } else {
                    None
                }
            } else {
                None
            };

            adapters.push(AdapterInfo {
                luid: AdapterLuid::from_luid(desc.AdapterLuid),
                vendor_id: desc.VendorId,
                description: utf16_to_string(&desc.Description),
                dedicated_video_memory: desc.DedicatedVideoMemory as u64,
                current_usage,
            });
        }

        adapters
    }
}

pub(crate) fn adapter_address(luid: AdapterLuid) -> Option<PciAddress> {
    let luid = LUID {
        LowPart: luid.low,
        HighPart: luid.high,
    };
    unsafe { LUIDAdapter::new(luid) }
        .and_then(|adapter| unsafe { adapter.query() })
        .map(|address| PciAddress {
            bus: address.BusNumber,
            device: address.DeviceNumber,
            function: address.FunctionNumber,
        })
}

fn get_english_counter(query: PDH_HQUERY, name: &str) -> Option<PDH_HCOUNTER> {
    let key = name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();

    let mut counter = PDH_HCOUNTER::default();
    unsafe {
        let ret = PdhAddEnglishCounterW(query, PCWSTR::from_raw(key.as_ptr()), 0, &mut counter);
        if ret == ERROR_SUCCESS.0 && !counter.is_invalid() {
            Some(counter)
        } else {
            sinf_debug!("`PdhAddEnglishCounterW` failed to add counter `{name}`: {ret:x}");
            None
        }
    }
}

pub(crate) struct GpuUtilizationQuery {
    query: PDH_HQUERY,
    counter: Option<PDH_HCOUNTER>,
}

// SAFETY: PDH query handles are process-wide and are only mutated through
// `GpusInner::refresh(&mut self)`. Public shared access only reads cached GPUs.
unsafe impl Send for GpuUtilizationQuery {}
// SAFETY: See the `Send` impl above; no shared reference calls PDH.
unsafe impl Sync for GpuUtilizationQuery {}

impl GpuUtilizationQuery {
    pub(crate) fn new() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != ERROR_SUCCESS.0 {
                sinf_debug!("GpuUtilizationQuery::new: PdhOpenQueryW failed");
                return None;
            }
        }

        Some(Self {
            query,
            counter: get_english_counter(query, r"\GPU Engine(*)\Utilization Percentage"),
        })
    }

    pub(crate) fn refresh(&self) {
        unsafe {
            PdhCollectQueryData(self.query);
        }
    }

    pub(crate) fn utilization_items(&self) -> Vec<UtilizationItem> {
        let Some(counter) = self.counter else {
            return Vec::new();
        };

        let mut buffer_size = 0u32;
        let mut item_count = 0u32;

        unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            );

            if buffer_size == 0 || item_count == 0 {
                return Vec::new();
            }
            let mut buffer = vec![0u8; buffer_size as usize];

            let status = PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
            );

            if status != ERROR_SUCCESS.0 {
                return Vec::new();
            }
            let items = std::slice::from_raw_parts(
                buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                item_count as usize,
            );

            items
                .iter()
                .map(|item| UtilizationItem {
                    name: PCWSTR(item.szName.0).to_string().unwrap_or_default(),
                    value: item.FmtValue.Anonymous.doubleValue as f32,
                })
                .collect()
        }
    }
}

impl Drop for GpuUtilizationQuery {
    fn drop(&mut self) {
        if let Some(counter) = self.counter
            && !counter.is_invalid()
        {
            unsafe {
                PdhRemoveCounter(counter);
            }
        }
        if !self.query.is_invalid() {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}
