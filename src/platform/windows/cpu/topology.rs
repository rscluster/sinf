use crate::sys::ffi::cpu;
use crate::{Cpu, CpuRefreshKind, Error as SError};

use super::CpuInner;

pub(crate) fn get_physical_core_count() -> Result<usize, SError> {
    cpu::physical_core_count()
        .ok_or_else(|| SError::Other("failed to retrieve physical core count".into()))
}

pub(crate) fn init_cpus(refresh_kind: CpuRefreshKind) -> Vec<Cpu> {
    let sys_info = cpu::system_info();
    let (vendor_id, brand) = cpu::get_vendor_id_and_brand(&sys_info);
    let nb_cpus = sys_info.num_processors as usize;
    let frequencies = if refresh_kind.frequency() {
        cpu::get_frequencies(nb_cpus)
    } else {
        vec![0; nb_cpus]
    };
    let mut ret = Vec::with_capacity(nb_cpus + 1);
    for (nb, frequency) in frequencies.iter().enumerate() {
        ret.push(Cpu {
            inner: CpuInner::new_with_values(
                format!("CPU {}", nb + 1),
                vendor_id.clone(),
                brand.clone(),
                *frequency,
            ),
        });
    }
    ret
}
