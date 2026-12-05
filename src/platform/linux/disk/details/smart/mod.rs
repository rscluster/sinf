mod ata;
mod nvme;

#[derive(Default)]
pub(super) struct SmartData {
    pub(super) healthy: Option<bool>,
    pub(super) temperature_celsius: Option<f32>,
    pub(super) wear_level_percent: Option<f32>,
    pub(super) power_on_hours: Option<u64>,
    pub(super) reallocated_sectors: Option<u64>,
    pub(super) pending_sectors: Option<u64>,
    pub(super) media_errors: Option<u64>,
}

pub(super) fn read(device: &str, is_ssd: bool) -> Option<SmartData> {
    if device.starts_with("nvme") {
        nvme::read(device)
    } else {
        ata::read(device, is_ssd)
    }
}
