use super::names::parse_names;

#[test]
fn parses_gpu_names_and_resets_on_class_section() {
    let fixture = "\
10de  NVIDIA Corporation
\t2d59  GB206M [GeForce RTX 5060 Max-Q / Mobile]
\t\t1028 0b9c  Subsystem ignored
8086  Intel Corporation
\ta78b  Raptor Lake-S UHD Graphics
C 03  Display controller
\t0001  VGA controller
";
    let names = parse_names(fixture, &[(0x10de, 0x2d59), (0x8086, 0xa78b)]).expect("names");
    assert_eq!(
        names
            .get(&(0x10de, 0x2d59))
            .map(|(v, m)| (v.as_str(), m.as_deref())),
        Some((
            "NVIDIA Corporation",
            Some("GB206M [GeForce RTX 5060 Max-Q / Mobile]")
        ))
    );
    assert_eq!(
        names
            .get(&(0x8086, 0xa78b))
            .map(|(v, m)| (v.as_str(), m.as_deref())),
        Some(("Intel Corporation", Some("Raptor Lake-S UHD Graphics")))
    );
    assert!(parse_names(fixture, &[(0x8086, 0x0001)]).is_none());
}
