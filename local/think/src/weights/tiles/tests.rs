use super::tiles;

#[test]
fn a_row_lands_in_its_tile_with_codes_in_lane_order() {
    let mut block = vec![0u8; 34];
    block[0] = 7;
    block[1] = 9;
    for (element, code) in block[2..].iter_mut().enumerate() {
        *code = element as u8;
    }
    let mut bytes = vec![0u8; 34 * 2];
    bytes[34..].copy_from_slice(&block);
    let mut out = vec![0u8; 64 * 32 + 64 * 2];
    let padded = tiles(&bytes, 2, 32, &mut out);
    assert_eq!(padded, 64);
    let row = &out[32..64];
    assert_eq!(&row[..8], &[0, 1, 2, 3, 16, 17, 18, 19]);
    assert_eq!(&row[24..], &[12, 13, 14, 15, 28, 29, 30, 31]);
    assert_eq!(&out[64 * 32 + 2..64 * 32 + 4], &[7, 9]);
}
