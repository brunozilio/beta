use super::pbkdf2_sha256;
use crate::hmac::hmac_sha256;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_published_vectors_hold() {
    assert_eq!(
        hex(&pbkdf2_sha256(b"password", b"salt", 1)),
        "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
    );
    assert_eq!(
        hex(&pbkdf2_sha256(b"password", b"salt", 4096)),
        "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a"
    );
}

#[test]
fn a_long_password_and_a_long_salt_agree_with_the_plain_definition() {
    let (password, salt) = ([7u8; 100], [9u8; 90]);
    let first = hmac_sha256(&password, &[&salt[..], &[0, 0, 0, 1]].concat());
    let second = hmac_sha256(&password, &first);
    let both: Vec<u8> = first.iter().zip(second).map(|(a, b)| a ^ b).collect();
    assert_eq!(pbkdf2_sha256(&password, &salt, 2).to_vec(), both);
}
