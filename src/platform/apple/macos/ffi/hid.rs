use std::ptr::NonNull;

use objc2_core_foundation::{
    CFAllocator, CFArray, CFDictionary, CFNumber, CFRetained, CFString, kCFAllocatorDefault,
};
use objc2_io_kit::{IOHIDEventSystemClient, IOHIDServiceClient};

#[repr(C)]
pub(crate) struct IOHIDEvent(libc::c_void);

objc2_core_foundation::cf_type!(
    unsafe impl IOHIDEvent {}
);

#[allow(non_upper_case_globals)]
pub(crate) const kIOHIDEventTypeTemperature: i64 = 15;

#[inline]
#[allow(non_snake_case)]
pub(crate) fn IOHIDEventFieldBase(event_type: i64) -> i64 {
    event_type << 16
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOHIDEventSystemClientCreate(
        allocator: Option<&CFAllocator>,
    ) -> Option<NonNull<IOHIDEventSystemClient>>;

    fn IOHIDEventSystemClientSetMatching(
        client: &IOHIDEventSystemClient,
        matches: &CFDictionary,
    ) -> i32;

    fn IOHIDServiceClientCopyEvent(
        service: &IOHIDServiceClient,
        v0: i64,
        v1: i32,
        v2: i64,
    ) -> Option<NonNull<IOHIDEvent>>;

    fn IOHIDEventGetFloatValue(event: &IOHIDEvent, field: i64) -> f64;
}

const HID_DEVICE_PROPERTY_PRODUCT: &str = "Product";

#[allow(non_upper_case_globals)]
const kIOHIDSerialNumberKey: &str = "SerialNumber";

const HID_DEVICE_PROPERTY_PRIMARY_USAGE: &str = "PrimaryUsage";
const HID_DEVICE_PROPERTY_PRIMARY_USAGE_PAGE: &str = "PrimaryUsagePage";

#[allow(non_upper_case_globals)]
const kHIDPage_AppleVendor: i32 = 0xff00;

#[allow(non_upper_case_globals)]
const kHIDUsage_AppleVendor_TemperatureSensor: i32 = 0x0005;

pub(crate) struct HidTemperatureClient {
    client: Option<CFRetained<IOHIDEventSystemClient>>,
}

// SAFETY: `client` is never mutated through a shared reference.
unsafe impl Send for HidTemperatureClient {}
// SAFETY: Same as `Send`.
unsafe impl Sync for HidTemperatureClient {}

impl HidTemperatureClient {
    pub(crate) fn new() -> Self {
        Self { client: None }
    }

    pub(crate) fn services(&mut self) -> Vec<HidServiceClient> {
        let keys = [
            &*CFString::from_static_str(HID_DEVICE_PROPERTY_PRIMARY_USAGE_PAGE),
            &*CFString::from_static_str(HID_DEVICE_PROPERTY_PRIMARY_USAGE),
        ];

        let nums = [
            &*CFNumber::new_i32(kHIDPage_AppleVendor),
            &*CFNumber::new_i32(kHIDUsage_AppleVendor_TemperatureSensor),
        ];

        let matches = CFDictionary::from_slices(&keys, &nums);
        let matches = matches.as_opaque();

        unsafe {
            if self.client.is_none() {
                let Some(client) = IOHIDEventSystemClientCreate(kCFAllocatorDefault) else {
                    return Vec::new();
                };
                // SAFETY: `IOHIDEventSystemClientCreate` returns a +1 retained value.
                self.client = Some(CFRetained::from_raw(client));
            }

            let Some(client) = self.client.as_ref() else {
                return Vec::new();
            };

            let _ = IOHIDEventSystemClientSetMatching(client, matches);

            let Some(services) = client.services() else {
                return Vec::new();
            };

            // SAFETY: The return type is documented to be a CFArray of IOHIDServiceClient.
            let services = CFRetained::cast_unchecked::<CFArray<IOHIDServiceClient>>(services);
            services.into_iter().map(HidServiceClient).collect()
        }
    }
}

pub(crate) struct HidServiceClient(CFRetained<IOHIDServiceClient>);

// SAFETY: The retained service handle is only read through `&self`.
unsafe impl Send for HidServiceClient {}
// SAFETY: Same as `Send`.
unsafe impl Sync for HidServiceClient {}

impl HidServiceClient {
    pub(crate) fn name(&self) -> Option<String> {
        let key = CFString::from_static_str(HID_DEVICE_PROPERTY_PRODUCT);
        self.property_string(&key)
    }

    pub(crate) fn serial(&self) -> Option<String> {
        let key = CFString::from_static_str(kIOHIDSerialNumberKey);
        self.property_string(&key)
    }

    fn property_string(&self, key: &CFString) -> Option<String> {
        self.0
            .property(key)?
            .downcast::<CFString>()
            .ok()
            .map(|value| value.to_string())
    }

    pub(crate) fn temperature(&self) -> Option<f32> {
        unsafe {
            let event = IOHIDServiceClientCopyEvent(&self.0, kIOHIDEventTypeTemperature, 0, 0)?;
            // SAFETY: `IOHIDServiceClientCopyEvent` is a "copy" function (+1 retain count).
            let event = CFRetained::from_raw(event);
            Some(
                IOHIDEventGetFloatValue(&event, IOHIDEventFieldBase(kIOHIDEventTypeTemperature))
                    as f32,
            )
        }
    }
}
