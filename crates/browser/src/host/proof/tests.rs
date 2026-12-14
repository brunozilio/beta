use super::*;

#[test]
fn a_proof_names_its_role_and_never_uses_the_install_key_itself() {
    let key = b"0123456789abcdef0123456789abcdef";
    let link = link_key(key);
    let nonce = [7u8; NONCE];
    assert_ne!(link, socket_key(key));
    assert_ne!(link.as_slice(), key.as_slice());
    assert_ne!(
        signed(&link, "hub", &[&nonce]),
        signed(&link, "client", &[&nonce])
    );
    let direct = base64::encode(&hmac_sha256(key, &[b"hub".as_slice(), &nonce].concat()));
    assert_ne!(signed(&link, "hub", &[&nonce]), direct);
}

#[test]
fn nonces_are_fresh_and_only_whole_ones_are_read() {
    assert_ne!(nonce().unwrap(), nonce().unwrap());
    assert_eq!(nonce_of(&base64::encode(&[1u8; NONCE])), Some([1u8; NONCE]));
    assert_eq!(nonce_of(&base64::encode(&[1u8; 8])), None);
    assert_eq!(nonce_of("not base64!"), None);
}
