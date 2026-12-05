#![allow(dead_code)]

use std::ffi::CStr;
use std::num::NonZeroU32;
use std::ptr::NonNull;

use libc::c_char;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType, kCFAllocatorDefault};
#[cfg(target_os = "macos")]
use objc2_io_kit::IOBSDNameMatching;
use objc2_io_kit::{
    IOIteratorNext, IOObjectConformsTo, IOObjectRelease, IORegistryEntryCreateCFProperties,
    IORegistryEntryCreateCFProperty, IORegistryEntryGetChildIterator, IORegistryEntryGetName,
    IORegistryEntryGetParentEntry, IORegistryGetRootEntry, IOServiceGetMatchingService,
    IOServiceGetMatchingServices, IOServiceMatching, io_iterator_t, kIOReturnSuccess,
};

// Use kIOMasterPortDefault on macOS to support older OS versions.
#[allow(deprecated)]
#[cfg(target_os = "macos")]
static MAIN_PORT: &libc::mach_port_t = unsafe { &objc2_io_kit::kIOMasterPortDefault };

// iOS, watchOS, tvOS and visionOS only have the newer symbol.
#[cfg(not(target_os = "macos"))]
static MAIN_PORT: &libc::mach_port_t = unsafe { &objc2_io_kit::kIOMainPortDefault };

pub(crate) fn main_port() -> libc::mach_port_t {
    *MAIN_PORT
}

pub(crate) struct IoObject(NonZeroU32);

impl IoObject {
    fn new(object: u32) -> Option<Self> {
        NonZeroU32::new(object).map(Self)
    }

    pub(crate) fn raw(&self) -> u32 {
        self.0.get()
    }

    pub(crate) fn parent(&self, plane: &CStr) -> Option<Self> {
        let mut parent = 0;
        let result = unsafe {
            IORegistryEntryGetParentEntry(self.raw(), plane.as_ptr() as *mut _, &mut parent)
        };
        if result != libc::KERN_SUCCESS {
            return None;
        }
        Self::new(parent)
    }

    pub(crate) fn children(&self, plane: &CStr) -> Option<ServiceIterator> {
        let mut iterator = 0;
        let result = unsafe {
            IORegistryEntryGetChildIterator(self.raw(), plane.as_ptr() as *mut _, &mut iterator)
        };
        if result != libc::KERN_SUCCESS {
            return None;
        }
        Self::new(iterator).map(|iterator| ServiceIterator { iterator })
    }

    pub(crate) fn property(&self, key: &CFString) -> Option<CFRetained<CFType>> {
        unsafe { IORegistryEntryCreateCFProperty(self.raw(), Some(key), kCFAllocatorDefault, 0) }
    }

    pub(crate) fn all_properties(&self) -> Option<CFRetained<CFDictionary<CFString, CFType>>> {
        let mut properties: Option<NonNull<CFDictionary<CFString, CFType>>> = None;
        let result = unsafe {
            IORegistryEntryCreateCFProperties(
                self.raw(),
                &mut properties as *mut _ as *mut _,
                None,
                0,
            )
        };
        if result != kIOReturnSuccess {
            return None;
        }
        let properties = properties?;
        Some(unsafe { CFRetained::from_raw(properties) })
    }

    pub(crate) fn name(&self) -> Option<String> {
        let mut name = [0 as c_char; 128];
        let result = unsafe { IORegistryEntryGetName(self.raw(), &mut name) };
        if result != libc::KERN_SUCCESS {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(name.as_ptr() as *const u8, name.len()) };
        CStr::from_bytes_until_nul(bytes)
            .ok()?
            .to_str()
            .ok()
            .map(str::to_owned)
    }

    pub(crate) fn conforms_to(&self, class_name: &CStr) -> bool {
        unsafe { IOObjectConformsTo(self.raw(), class_name.as_ptr() as *mut _) }
    }
}

impl Drop for IoObject {
    fn drop(&mut self) {
        IOObjectRelease(self.raw());
    }
}

pub(crate) struct ServiceIterator {
    iterator: IoObject,
}

impl Iterator for ServiceIterator {
    type Item = IoObject;

    fn next(&mut self) -> Option<Self::Item> {
        IoObject::new(IOIteratorNext(self.iterator.raw()))
    }
}

fn services_from_matching(matching: CFRetained<CFDictionary>) -> Option<ServiceIterator> {
    let mut iterator: io_iterator_t = 0;
    let result =
        unsafe { IOServiceGetMatchingServices(main_port(), Some(matching), &mut iterator) };
    if result != kIOReturnSuccess {
        return None;
    }
    IoObject::new(iterator).map(|iterator| ServiceIterator { iterator })
}

pub(crate) fn matching_services(class_name: &CStr) -> Option<ServiceIterator> {
    let matching = unsafe { IOServiceMatching(class_name.as_ptr()) }?;
    let matching = CFRetained::<CFDictionary>::from(&matching);
    services_from_matching(matching)
}

#[cfg(target_os = "macos")]
pub(crate) fn bsd_name_matching(bsd_name: &[u8]) -> Option<ServiceIterator> {
    let matching = unsafe { IOBSDNameMatching(main_port(), 0, bsd_name.as_ptr().cast()) }?;
    let matching = CFRetained::<CFDictionary>::from(&matching);
    services_from_matching(matching)
}

pub(crate) fn matching_service(class_name: &CStr) -> Option<IoObject> {
    let matching = unsafe { IOServiceMatching(class_name.as_ptr()) }?;
    let matching = CFRetained::<CFDictionary>::from(&matching);
    IoObject::new(unsafe { IOServiceGetMatchingService(main_port(), Some(matching)) })
}

pub(crate) fn registry_root() -> Option<IoObject> {
    IoObject::new(unsafe { IORegistryGetRootEntry(main_port()) })
}
