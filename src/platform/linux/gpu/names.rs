use std::collections::{HashMap, HashSet};
use std::fs::{self, read_dir};

use crate::{Gpu, PCI};

use super::{GpuInner, GpusInner};
use crate::platform::linux::ffi::text as text_search;

type GpuNames = HashMap<(u32, u32), (String, Option<String>)>;

const PCI_IDS_PATHS: [&str; 3] = [
    "/usr/share/hwdata/pci.ids",
    "/usr/share/misc/pci.ids",
    "/usr/share/pci.ids",
];

impl GpusInner {
    pub(crate) fn new_with_names() -> Result<Self, crate::Error> {
        let mut inner = Self::new()?;
        inner.refresh_names();
        Ok(inner)
    }

    fn refresh_names(&mut self) {
        self.gpus = named_gpus();
    }
}

pub(super) fn named_gpus() -> Vec<Gpu> {
    let devices = pci_gpu_devices();
    if devices.is_empty() {
        return Vec::new();
    }
    let targets: Vec<(u32, u32)> = devices
        .iter()
        .map(|(_, vendor, device)| (*vendor, *device))
        .collect();
    let names = pci_names(&targets);
    let mut gpus: Vec<Gpu> = devices
        .into_iter()
        .filter_map(|(pci, vendor_id, device_id)| {
            let (vendor, model) = names.get(&(vendor_id, device_id))?;
            Some(Gpu {
                inner: GpuInner::new(pci, vendor, model.as_ref()),
            })
        })
        .collect();
    gpus.sort();
    gpus
}

pub(super) fn pci_gpu_devices() -> Vec<(PCI, u32, u32)> {
    let Ok(entries) = read_dir("/sys/bus/pci/devices") else {
        return Vec::new();
    };
    let mut devices = Vec::new();
    let mut buffer = String::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(pci) = entry.file_name().to_string_lossy().parse::<PCI>() else {
            continue;
        };
        if super::sysfs::read_file(path.join("class"), &mut buffer).is_err()
            || !buffer.trim().starts_with("0x03")
        {
            continue;
        }
        let Some(vendor) = read_hex(&path.join("vendor"), &mut buffer) else {
            continue;
        };
        let Some(device) = read_hex(&path.join("device"), &mut buffer) else {
            continue;
        };
        devices.push((pci, vendor, device));
    }
    devices.sort_by(|left, right| left.0.cmp(&right.0));
    devices
}

fn read_hex(path: &std::path::Path, buffer: &mut String) -> Option<u32> {
    super::sysfs::read_file(path, buffer).ok()?;
    let value = buffer.trim().strip_prefix("0x")?;
    u32::from_str_radix(value, 16).ok()
}

fn pci_names(targets: &[(u32, u32)]) -> GpuNames {
    for path in PCI_IDS_PATHS {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        if let Some(names) = parse_names(&text, targets) {
            return names;
        }
    }
    HashMap::new()
}

pub(super) fn parse_names(text: &str, targets: &[(u32, u32)]) -> Option<GpuNames> {
    let wanted: HashSet<(u32, u32)> = targets.iter().copied().collect();
    let mut vendors: HashMap<u32, String> = HashMap::new();
    let mut models: HashMap<(u32, u32), String> = HashMap::new();
    for &(vendor_id, device_id) in &wanted {
        let pattern = format!("\n{vendor_id:04x}  ");
        let vendor_start = match text_search::find(text, &pattern) {
            Some(position) => position + 1,
            None if text.starts_with(&format!("{vendor_id:04x}  ")) => 0,
            None => return None,
        };
        let vendor_end = text_search::find(&text[vendor_start..], "\n")
            .map_or(text.len(), |offset| vendor_start + offset);
        let vendor_line = &text[vendor_start..vendor_end];
        let (_, vendor_name) = parse_id_name(vendor_line)?;
        vendors.insert(vendor_id, vendor_name.to_string());
        let block_end = block_end(text, vendor_end);
        let block = &text[vendor_end..block_end];
        let device_pattern = format!("\n\t{device_id:04x}  ");
        let position = text_search::find(block, &device_pattern)?;
        let rest = &block[position + device_pattern.len()..];
        let name = rest.lines().next().unwrap_or_default().trim();
        if name.is_empty() {
            return None;
        }
        models.insert((vendor_id, device_id), name.to_string());
    }
    if models.len() != wanted.len() {
        return None;
    }
    targets
        .iter()
        .map(|key| {
            let vendor = vendors
                .get(&key.0)
                .cloned()
                .or_else(|| crate::gpu::gpu_vendor_name(key.0).map(str::to_owned))?;
            Some((*key, (vendor, models.get(key).cloned())))
        })
        .collect()
}

fn block_end(text: &str, start: usize) -> usize {
    let mut index = start;
    while index < text.len() {
        let (line_end, next_line) = match text_search::find(&text[index..], "\n") {
            Some(offset) => (index + offset, index + offset + 1),
            None => (text.len(), text.len()),
        };
        let line = &text[index..line_end];
        if !line.is_empty() && !line.starts_with('#') && !line.starts_with('\t') {
            return index;
        }
        index = next_line;
    }
    text.len()
}

fn parse_id_name(line: &str) -> Option<(&str, &str)> {
    let (id, name) = line.split_once(' ')?;
    let name = name.trim();
    (id.len() == 4 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) && !name.is_empty())
        .then_some((id, name))
}
