use super::PublicKey;

const VECTORS: &str = include_str!("vectors.txt");

fn bytes(hex: &str) -> Vec<u8> {
    let pairs = hex.trim_matches('-').as_bytes().chunks(2);
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    pairs.map(byte).collect()
}

#[test]
fn every_wycheproof_signature_is_judged_as_published() {
    let mut key = None;
    let (mut valid, mut invalid) = (0, 0);
    for line in VECTORS.lines() {
        let parts: Vec<&str> = line.split(' ').collect();
        if let ["key", modulus, exponent] = parts[..] {
            key = Some(PublicKey::new(&bytes(modulus), &bytes(exponent)).unwrap());
            continue;
        }
        let right = key
            .as_ref()
            .unwrap()
            .signed_sha256(&bytes(parts[2]), &bytes(parts[3]));
        assert_eq!(right, parts[1] == "valid", "vector {}", parts[0]);
        match right {
            true => valid += 1,
            false => invalid += 1,
        }
    }
    assert_eq!((valid, invalid), (17, 501));
}

#[test]
fn a_weak_or_impossible_key_is_refused() {
    let modulus = |bits: usize| {
        let mut made = vec![0xff; bits / 8];
        made[0] = 0x80;
        made
    };
    let common = [1, 0, 1];
    assert!(PublicKey::new(&modulus(2_048), &common).is_ok());
    assert!(PublicKey::new(&modulus(1_024), &common).is_err());
    assert!(PublicKey::new(&modulus(16_384), &common).is_err());
    let mut padded = vec![0; 200];
    padded.extend(modulus(1_024));
    assert!(PublicKey::new(&padded, &common).is_err());
    let mut even = modulus(2_048);
    even[255] = 0xfe;
    assert!(PublicKey::new(&even, &common).is_err());
    for exponent in [&[][..], &[0], &[1], &[2], &[1, 0, 0, 0, 1]] {
        assert!(
            PublicKey::new(&modulus(2_048), exponent).is_err(),
            "{exponent:?}"
        );
    }
}
