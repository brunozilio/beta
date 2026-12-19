use super::*;

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

#[test]
fn a_request_is_admitted_once_with_a_proof_over_the_nonce_the_hub_gave() {
    let guard = Guard::new(KEY);
    let link = proof::link_key(KEY);
    let greeting = guard.greet(&[1u8; NONCE]).unwrap();
    let nonce = encoding::base64::encode(&greeting.nonce);
    let body = br#"{"op":"browsers"}"#;
    let shown = proof::signed(&link, "client", &[&greeting.nonce, body]);
    assert_eq!(guard.admit(&nonce, &shown, b"{}"), None);
    assert_eq!(guard.admit(&nonce, &shown, body), Some(greeting.nonce));
    assert_eq!(guard.admit(&nonce, &shown, body), None);
}

#[test]
fn a_proof_under_another_key_or_over_an_unknown_nonce_is_refused() {
    let guard = Guard::new(KEY);
    let greeting = guard.greet(&[1u8; NONCE]).unwrap();
    let nonce = encoding::base64::encode(&greeting.nonce);
    let wrong = proof::link_key(b"another key");
    let shown = proof::signed(&wrong, "client", &[&greeting.nonce, b"{}"]);
    assert_eq!(guard.admit(&nonce, &shown, b"{}"), None);
    let link = proof::link_key(KEY);
    let invented = [9u8; NONCE];
    let shown = proof::signed(&link, "client", &[&invented, b"{}"]);
    let invented = encoding::base64::encode(&invented);
    assert_eq!(guard.admit(&invented, &shown, b"{}"), None);
}
