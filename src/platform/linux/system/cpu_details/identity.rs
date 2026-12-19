use std::fs;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CpuIdentity {
    pub(super) vendor_id: Option<String>,
    pub(super) model_name: Option<String>,
    pub(super) family: Option<u32>,
    pub(super) model: Option<u32>,
    pub(super) stepping: Option<u32>,
    pub(super) microcode: Option<String>,
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

pub(super) fn parse_identity(content: &str) -> CpuIdentity {
    let mut identity = CpuIdentity::default();
    let mut in_first_block = false;
    let mut seen_processor = false;

    for line in content.lines() {
        if line.trim().is_empty() {
            if in_first_block {
                break;
            }
            continue;
        }
        in_first_block = true;

        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "processor" => {
                if seen_processor {
                    break;
                }
                seen_processor = true;
            }
            "vendor_id" => identity.vendor_id = non_empty(value),
            "model name" => identity.model_name = non_empty(value),
            "cpu family" => identity.family = value.trim().parse().ok(),
            "model" => identity.model = value.trim().parse().ok(),
            "stepping" => identity.stepping = value.trim().parse().ok(),
            "microcode" => identity.microcode = non_empty(value),
            _ => {}
        }
    }

    identity
}

pub(super) fn identity() -> CpuIdentity {
    fs::read_to_string("/proc/cpuinfo")
        .map(|content| parse_identity(&content))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{CpuIdentity, parse_identity};

    #[test]
    fn parses_first_processor_block() {
        let content = "\
processor\t: 0
vendor_id\t: AuthenticAMD
cpu family\t: 25
model\t\t: 68
model name\t: AMD Ryzen 7 7735HS with Radeon Graphics
stepping\t: 1
microcode\t: 0xa404108
flags\t\t: fpu vme

processor\t: 1
vendor_id\t: GenuineIntel
cpu family\t: 6
model\t\t: 1
model name\t: Should Not Be Used
stepping\t: 2
microcode\t: 0x0
";
        assert_eq!(
            parse_identity(content),
            CpuIdentity {
                vendor_id: Some("AuthenticAMD".to_owned()),
                model_name: Some("AMD Ryzen 7 7735HS with Radeon Graphics".to_owned()),
                family: Some(25),
                model: Some(68),
                stepping: Some(1),
                microcode: Some("0xa404108".to_owned()),
            }
        );
    }

    #[test]
    fn missing_keys_stay_none() {
        let content = "processor\t: 0\nBogoMIPS\t: 48.00\nFeatures\t: fp asimd\n\n";
        assert_eq!(parse_identity(content), CpuIdentity::default());
    }
}
