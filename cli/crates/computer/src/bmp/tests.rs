use super::bmp;

fn file(height: i32, pixels: &[u8]) -> Vec<u8> {
    let mut made = vec![0; 54];
    made[..2].copy_from_slice(b"BM");
    made[10..14].copy_from_slice(&54u32.to_le_bytes());
    made[18..22].copy_from_slice(&1u32.to_le_bytes());
    made[22..26].copy_from_slice(&height.to_le_bytes());
    made[28] = 32;
    made.extend_from_slice(pixels);
    made
}

#[test]
fn rows_are_read_in_the_order_the_header_says() {
    let pixels = [1, 2, 3, 0, 4, 5, 6, 0];
    assert_eq!(bmp(&file(2, &pixels)).unwrap().rgb, [6, 5, 4, 3, 2, 1]);
    assert_eq!(bmp(&file(-2, &pixels)).unwrap().rgb, [3, 2, 1, 6, 5, 4]);
    assert!(bmp(&file(3, &pixels)).is_err());
    assert!(bmp(b"PNG").is_err());
}
