use std::sync::OnceLock;

use crate::sys::ffi::disk::{DEVSTAT_READ, DEVSTAT_WRITE, GeomSnapshot, initialize_geom};
use crate::sys::utils::c_buf_to_utf8_str;

use super::values::GetValues;

pub(super) fn refresh_disk_io<T: GetValues>(disks: &mut [T]) {
    static GEOM_STATS: OnceLock<Result<(), ()>> = OnceLock::new();

    if GEOM_STATS.get_or_init(initialize_geom).is_err() {
        return;
    }
    let Some(mut snap) = GeomSnapshot::new() else {
        return;
    };
    for device in snap.iter() {
        let Some(device_name) = c_buf_to_utf8_str(device.device_name()) else {
            continue;
        };
        let dev_stat_name = format!("{device_name}{}", device.unit_number());

        for disk in disks
            .iter_mut()
            .filter(|d| d.dev_id().is_some_and(|id| *id == dev_stat_name))
        {
            disk.update_old();
            *disk.get_read() = device.bytes(DEVSTAT_READ);
            *disk.get_written() = device.bytes(DEVSTAT_WRITE);
        }
    }

    // thread_local!

    // DEV_INFO.with_borrow_mut(|dev_info| { let Some(stat_info) = dev_info.get_devs() else { return };

    // let numdevs = (*dinfo).numdevs; if numdevs < 0 {

    // for disk in disks.iter_mut().filter(|d| d.dev_id().is_some_and(|id| *id == dev_stat_name)) { disk.update_old();
}
