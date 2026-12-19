use super::{Expected, claims};
use encoding::base64;

const GOOD: &str =
    r#"{"iss":"https://id.acme.com","aud":"agents","nonce":"n1","exp":2000,"sub":"42"}"#;

fn read(body: &str) -> Result<json::Value, String> {
    let token = format!(
        "e30.{}.sig",
        base64::encode_url(body.as_bytes()).trim_end_matches('=')
    );
    let expected = Expected {
        issuer: "https://id.acme.com",
        client: "agents",
        nonce: "n1",
        now: 1000.0,
    };
    claims(&token, &expected)
}

#[test]
fn only_a_fresh_answer_to_this_sign_in_for_this_application_is_taken() {
    assert!(read(GOOD).is_ok());
    let many = r#""aud":["agents","other"]"#;
    assert!(read(&GOOD.replace(r#""aud":"agents""#, &format!(r#"{many},"azp":"agents""#))).is_ok());
    for (from, to) in [
        ("https://id.acme.com", "https://evil.example"),
        (r#""aud":"agents""#, r#""aud":"other""#),
        (r#""aud":"agents""#, many),
        (r#""nonce":"n1""#, r#""nonce":"n2""#),
        (r#","exp":2000"#, ""),
        (r#""exp":2000"#, r#""exp":500"#),
        (r#""exp":2000"#, r#""exp":2000,"nbf":1900"#),
        (r#""sub":"42""#, r#""sub":"""#),
    ] {
        assert!(read(&GOOD.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn a_token_that_is_not_one_is_refused() {
    let expected = Expected {
        issuer: "",
        client: "",
        nonce: "",
        now: 0.0,
    };
    for token in ["", "a.b", "e30.%%%.x", "e30.e30.x"] {
        assert!(claims(token, &expected).is_err(), "{token}");
    }
}
