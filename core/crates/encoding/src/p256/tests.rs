use super::{is_key, signed};

const CASES: &str = include_str!("wycheproof.tsv");
const KEY: &str = "0460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299";
const SAMPLE: &str = "3046022100efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716022100f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8";
const ORDER: &str = "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551";

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex
        .chars()
        .map(|digit| digit.to_digit(16).unwrap() as u8)
        .collect();
    digits.chunks(2).map(|two| two[0] << 4 | two[1]).collect()
}

fn der(r: &str, s: &str) -> Vec<u8> {
    let part = |hex: &str| {
        let bytes = bytes(hex);
        [vec![2, bytes.len() as u8], bytes].concat()
    };
    let inside = [part(r), part(s)].concat();
    [vec![0x30, inside.len() as u8], inside].concat()
}

#[test]
fn every_published_case_is_judged_as_it_should_be() {
    let mut seen = 0;
    for line in CASES.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [case, result, key, message, signature] = fields[..] else {
            panic!("{line}");
        };
        let told = signed(&bytes(key), &bytes(message), &bytes(signature));
        assert_eq!(told, result == "valid", "case {case}");
        seen += 1;
    }
    assert_eq!(seen, 484);
}

#[test]
fn the_example_of_rfc_6979_holds_and_any_change_breaks_it() {
    let (key, signature) = (bytes(KEY), bytes(SAMPLE));
    assert!(signed(&key, b"sample", &signature));
    assert!(!signed(&key, b"sampl", &signature));
    for at in 0..signature.len() {
        let mut changed = signature.clone();
        changed[at] ^= 1;
        assert!(!signed(&key, b"sample", &changed), "byte {at}");
    }
    for length in 0..signature.len() {
        assert!(!signed(&key, b"sample", &signature[..length]));
    }
    assert!(!signed(&key, b"sample", &[signature, vec![0]].concat()));
}

#[test]
fn a_scalar_of_zero_or_past_the_order_is_refused() {
    let key = bytes(KEY);
    let order = format!("00{ORDER}");
    for (r, s) in [
        ("00", "00"),
        ("00", "01"),
        ("01", "00"),
        (&order, "01"),
        ("01", &order),
        (&order, &order),
        ("ff", "01"),
        ("0001", "01"),
    ] {
        assert!(!signed(&key, b"sample", &der(r, s)), "{r} {s}");
    }
}

#[test]
fn only_a_point_on_the_curve_is_a_key() {
    let key = bytes(KEY);
    assert!(is_key(&key));
    for at in 0..key.len() {
        let mut changed = key.clone();
        changed[at] ^= 1;
        assert!(!is_key(&changed), "byte {at}");
    }
    assert!(!is_key(&[4; 65]));
    assert!(!is_key(&[0]));
    assert!(!is_key(&[0; 65]));
    assert!(!is_key(&[&[4u8][..], &[0; 64]].concat()));
    assert!(!is_key(&key[..64]));
    let past = format!("04ffffffff00000001000000000000000000000001000000000000000000000000{ORDER}");
    assert!(!is_key(&bytes(&past)[..65]));
}
