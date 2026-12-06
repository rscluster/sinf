use std::mem::size_of;

use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, EnumDisplayDevicesW,
};
use windows::Win32::UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME;
use windows::core::PCWSTR;

use crate::hardware::Display;

fn wide_to_string(buffer: &[u16]) -> String {
    let len = buffer.iter().position(|&value| value == 0).unwrap_or(0);
    String::from_utf16_lossy(&buffer[..len])
}

fn parse_monitor_id(device_id: &str) -> (Option<String>, Option<u16>) {
    let Some(rest) = device_id.strip_prefix("MONITOR\\") else {
        return (None, None);
    };
    let id = rest.split('\\').next().unwrap_or_default();
    if id.len() < 7 {
        return (None, None);
    }
    let manufacturer = id.get(..3).map(str::to_owned);
    let product_code = u16::from_str_radix(&id[3..7], 16).ok();
    (manufacturer, product_code)
}

pub(super) fn load() -> Vec<Display> {
    let mut displays = Vec::new();
    let mut index = 0u32;
    loop {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) }.0 == 0 {
            break;
        }
        index += 1;

        if device.StateFlags.0 & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.0 == 0 {
            continue;
        }

        let name = wide_to_string(&device.DeviceName);
        if name.is_empty() {
            continue;
        }

        let mut monitor = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let has_monitor = unsafe {
            EnumDisplayDevicesW(
                PCWSTR::from_raw(device.DeviceName.as_ptr()),
                0,
                &mut monitor,
                EDD_GET_DEVICE_INTERFACE_NAME,
            )
        }
        .0 != 0;

        let model = if has_monitor {
            wide_to_string(&monitor.DeviceString)
        } else {
            wide_to_string(&device.DeviceString)
        };
        let device_id = if has_monitor {
            wide_to_string(&monitor.DeviceID)
        } else {
            wide_to_string(&device.DeviceID)
        };
        let (manufacturer, product_code) = parse_monitor_id(&device_id);

        displays.push(Display {
            name,
            manufacturer,
            product_code,
            serial: None,
            week: None,
            year: None,
            width_mm: None,
            height_mm: None,
            model: (!model.is_empty()).then_some(model),
        });
    }
    displays
}

#[cfg(test)]
mod tests {
    use super::parse_monitor_id;

    #[test]
    fn parses_monitor_pnp_id() {
        let (manufacturer, product) =
            parse_monitor_id("MONITOR\\DEL40A1\\{4d36e96e-e325-11ce-bfc1-08002be10318}\\0001");
        assert_eq!(manufacturer.as_deref(), Some("DEL"));
        assert_eq!(product, Some(0x40a1));
    }
}
