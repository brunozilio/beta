use super::*;

#[test]
fn the_smallest_version_fits_the_byte_capacity_of_level_l() {
    assert_eq!(smallest_version(17), Some(1));
    assert_eq!(smallest_version(18), Some(2));
    assert_eq!(smallest_version(106), Some(5));
    assert_eq!(smallest_version(107), Some(6));
    assert_eq!(smallest_version(271), Some(10));
    assert_eq!(smallest_version(272), None);
}

#[test]
fn error_correction_matches_the_worked_example_of_the_standard() {
    let data = [
        0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC,
        0x11,
    ];
    let expected = [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55];
    assert_eq!(remainder(&data, 10), expected);
}

#[test]
fn every_version_fills_its_codewords() {
    let totals = [26, 44, 70, 100, 134, 172, 196, 242, 292, 346];
    for (version, total) in (1..=LARGEST_VERSION).zip(totals) {
        assert_eq!(interleaved(b"demo", version).len(), total);
    }
}
