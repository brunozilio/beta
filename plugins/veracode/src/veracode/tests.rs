use super::Veracode;
use signing::{Signer, Signing};

fn signing(secret: &str) -> Signing<'_> {
    Signing {
        method: "GET",
        url: "https://api.veracode.com/appsec/v1/applications?page=0&size=100",
        user: "vera01ei-3ddaeeb10ca690df3fee5e3bd1c329fa",
        secret,
        now_ms: 1_700_000_000_123,
        nonce: "000102030405060708090a0b0c0d0e0f",
    }
}

#[test]
fn a_call_is_signed_with_the_key_chain_as_veracode_asks() {
    let expected = "VERACODE-HMAC-SHA-256 id=3ddaeeb10ca690df3fee5e3bd1c329fa,ts=1700000000123,nonce=000102030405060708090a0b0c0d0e0f,sig=70efdd004ee88f27c06d7e38b108c0b1a71f2629a76a2976751bf85d142e4ad3";
    let key = format!("vera01es-{}", "0123456789abcdef".repeat(8));
    assert_eq!(Veracode.sign(&signing(&key)), Ok(expected.to_string()));
    assert_eq!(Veracode.scheme(), "veracode");
}

#[test]
fn a_key_that_is_not_hexadecimal_is_refused_without_showing_it() {
    let refused = Veracode.sign(&signing("vera01es-not-a-key")).unwrap_err();
    assert!(refused.contains("not a Veracode API key") && !refused.contains("not-a-key"));
    assert!(Veracode.sign(&signing("")).is_err());
}
