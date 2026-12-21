use super::{checked, media};

fn png(wide: u32, high: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(wide.to_be_bytes());
    bytes.extend(high.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

fn jpeg(wide: u16, high: u16) -> Vec<u8> {
    let mut bytes = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc4, 0, 2];
    bytes.extend([0xff, 0xc2, 0, 11, 8]);
    bytes.extend(high.to_be_bytes());
    bytes.extend(wide.to_be_bytes());
    bytes.extend([1, 1, 0x11, 0]);
    bytes
}

fn webp(kind: u8, frame: &[u8]) -> Vec<u8> {
    let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
    bytes.extend([b'V', b'P', b'8', kind]);
    bytes.extend([0; 4]);
    bytes.extend(frame);
    bytes
}

#[test]
fn a_png_a_jpeg_and_each_kind_of_webp_are_read_by_their_header() {
    assert_eq!(checked(&png(256, 256)), Ok("png"));
    assert_eq!(checked(&jpeg(640, 480)), Ok("jpg"));
    let lossy = [0, 0, 0, 0x9d, 0x01, 0x2a, 0x00, 0x01, 0x00, 0x01];
    assert_eq!(checked(&webp(b' ', &lossy)), Ok("webp"));
    let bits: u32 = 99 | (49 << 14);
    let mut lossless = vec![0x2f];
    lossless.extend(bits.to_le_bytes());
    assert_eq!(checked(&webp(b'L', &lossless)), Ok("webp"));
    let extended = [0, 0, 0, 0, 0xff, 0x03, 0, 0xff, 0x03, 0];
    assert_eq!(checked(&webp(b'X', &extended)), Ok("webp"));
    assert_eq!(media("0a.jpg"), "image/jpeg");
    assert_eq!(media("0a.webp"), "image/webp");
}

#[test]
fn a_photo_too_wide_too_heavy_unreadable_or_of_another_kind_is_refused() {
    assert!(checked(&png(1025, 10)).unwrap_err().contains("1025×10"));
    assert!(checked(&jpeg(10, 2000)).unwrap_err().contains("1024×1024"));
    let extended = [0, 0, 0, 0, 0x00, 0x04, 0, 0x00, 0x01, 0];
    assert!(checked(&webp(b'X', &extended)).is_err());
    assert!(checked(&png(0, 10)).is_err());
    assert!(
        checked(b"GIF89a\x01\0\x01\0")
            .unwrap_err()
            .contains("PNG, JPEG or WebP")
    );
    assert!(checked(&[0xff, 0xd8, 0xff, 0xda, 0, 2]).is_err());
    assert!(checked(&png(10, 10)[..18]).is_err());
    let mut heavy = png(10, 10);
    heavy.resize(1024 * 1024 + 1, 0);
    assert!(checked(&heavy).unwrap_err().contains("1 MB"));
}
