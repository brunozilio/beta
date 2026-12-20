use super::*;

#[test]
fn a_half_reads_as_the_same_number() {
    assert_eq!(half(0x3C00), 1.0);
    assert_eq!(half(0xC000), -2.0);
    assert_eq!(half(0x0001), 1.0 / 16_777_216.0);
    assert_eq!(half(0x7BFF), 65504.0);
}

#[test]
fn rounding_to_bfloat_keeps_ties_even() {
    assert_eq!(bf(1.0), 1.0);
    assert_eq!(bf(f32::from_bits(0x3F80_8000)), 1.0);
    assert_eq!(bf(f32::from_bits(0x3F81_8000)), f32::from_bits(0x3F82_0000));
    assert_eq!(bf(f32::from_bits(0x3F80_8001)), f32::from_bits(0x3F81_0000));
}

#[test]
fn an_eight_bit_block_scales_each_code() {
    let mut block = vec![0x00, 0x40];
    block.extend((0..32).map(|code: i8| (code - 16) as u8));
    let values = eight(&block);
    assert_eq!(values[0], -32.0);
    assert_eq!(values[31], 30.0);
}
