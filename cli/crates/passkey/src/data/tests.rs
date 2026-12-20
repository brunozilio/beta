use super::{CREATED, EXTENDED, MOVABLE, MOVED, PRESENT, VERIFIED, read};
use encoding::sha256::sha256;

const KEY: &str = "60fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299";

fn bytes(hex: &str) -> Vec<u8> {
    let digit = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
    (0..hex.len()).step_by(2).map(digit).collect()
}

fn head(flags: u8, count: u32) -> Vec<u8> {
    [&sha256(b"acme.com")[..], &[flags], &count.to_be_bytes()].concat()
}

fn key(algorithm: u8, y: &[u8]) -> Vec<u8> {
    let point = bytes(KEY);
    let start = [0xa5, 1, 2, 3, algorithm, 0x20, 1, 0x21, 0x58, 32];
    let middle = [0x22, 0x58, y.len() as u8];
    [&start[..], &point[..32], &middle, y].concat()
}

fn made(id: &[u8], key: &[u8]) -> Vec<u8> {
    let length = (id.len() as u16).to_be_bytes();
    let head = head(PRESENT | VERIFIED | CREATED, 0);
    [&head[..], &[0; 16], &length, id, key].concat()
}

#[test]
fn someone_must_be_there_and_be_known_to_the_device() {
    let told = |flags: u8| read(&head(flags, 258), "acme.com");
    let both = PRESENT | VERIFIED;
    assert_eq!(told(both).unwrap().count, 258);
    assert!(told(both | MOVABLE | MOVED).is_ok());
    for wrong in [
        0,
        PRESENT,
        VERIFIED,
        both | MOVED,
        both | CREATED,
        both | EXTENDED,
    ] {
        assert!(told(wrong).is_err(), "{wrong:x}");
    }
    assert!(read(&head(both, 0), "a.acme.com").is_err());
    let extended = [head(both | EXTENDED, 0), vec![0xa1, 0x61, b'a', 0xf5]].concat();
    assert!(read(&extended, "acme.com").is_ok());
    let more = [head(both, 0), vec![0]].concat();
    assert!(read(&more, "acme.com").is_err());
}

#[test]
fn only_a_whole_p_256_key_on_the_curve_is_kept() {
    let y = bytes(KEY)[32..].to_vec();
    let right = made(b"id", &key(0x26, &y));
    let created = read(&right, "acme.com").unwrap().created.unwrap();
    assert_eq!((created.id.as_slice(), created.key.len()), (&b"id"[..], 65));
    let mut off = y.clone();
    off[31] ^= 1;
    for wrong in [
        key(0x27, &y),
        key(0x26, &off),
        key(0x26, &y[..31]),
        vec![0xa0],
    ] {
        assert!(read(&made(b"id", &wrong), "acme.com").is_err());
    }
    assert!(read(&made(b"", &key(0x26, &y)), "acme.com").is_err());
    assert!(read(&made(&[1; 1_024], &key(0x26, &y)), "acme.com").is_err());
    for length in 37..right.len() {
        assert!(read(&right[..length], "acme.com").is_err(), "{length}");
    }
    assert!(read(&[right, vec![0xa0]].concat(), "acme.com").is_err());
}
