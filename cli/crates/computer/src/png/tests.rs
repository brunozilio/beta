use super::{adler, crc, png};
use crate::port::Picture;

#[test]
fn the_checksums_match_known_values() {
    assert_eq!(crc(b"123456789"), 0xcbf4_3926);
    assert_eq!(adler(b"Wikipedia"), 0x11e6_0398);
}

#[test]
fn a_flat_picture_is_a_small_well_formed_png() {
    let picture = Picture {
        width: 300,
        height: 200,
        rgb: vec![200; 300 * 200 * 3],
    };
    let made = png(&picture);
    assert!(made.starts_with(&super::SIGNATURE));
    assert_eq!(&made[12..16], b"IHDR");
    assert_eq!(&made[16..24], [0, 0, 1, 44, 0, 0, 0, 200]);
    assert_eq!(&made[made.len() - 8..made.len() - 4], b"IEND");
    assert!(made.len() < 3_000, "{}", made.len());
}
