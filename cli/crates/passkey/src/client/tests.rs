use super::{Expected, checked};

const EXPECTED: Expected = Expected {
    challenge: b"challenge",
    origin: "https://a.acme.com",
    rp: "a.acme.com",
};

fn told(text: &str) -> Result<(), String> {
    checked(text.as_bytes(), "webauthn.get", &EXPECTED)
}

#[test]
fn only_the_answer_to_this_question_from_this_address_is_taken() {
    let right = r#"{"type":"webauthn.get","challenge":"Y2hhbGxlbmdl","origin":"https://a.acme.com","crossOrigin":false}"#;
    assert_eq!(told(right), Ok(()));
    let later = right.replace("\"crossOrigin\":false", "\"later\":{\"a\":1}");
    assert_eq!(told(&later), Ok(()));
    for (from, to) in [
        ("webauthn.get", "webauthn.create"),
        ("webauthn.get", "payment.get"),
        ("Y2hhbGxlbmdl", "Y2hhbGxlbmdm"),
        ("Y2hhbGxlbmdl", "Y2hhbGxlbmdl="),
        ("Y2hhbGxlbmdl", ""),
        ("https://a.acme.com", "http://a.acme.com"),
        ("https://a.acme.com", "https://a.acme.com:444"),
        ("https://a.acme.com", "https://a.acme.com.evil.example"),
        ("https://a.acme.com", "https://acme.com"),
        ("crossOrigin\":false", "crossOrigin\":true"),
        ("crossOrigin\":false", "crossOrigin\":\"false\""),
        ("crossOrigin", "topOrigin"),
    ] {
        assert!(told(&right.replace(from, to)).is_err(), "{from} {to}");
    }
    for wrong in ["", "null", "[]", "{}", "{\"type\":"] {
        assert!(told(wrong).is_err(), "{wrong}");
    }
    assert!(checked(b"\xff", "webauthn.get", &EXPECTED).is_err());
}
