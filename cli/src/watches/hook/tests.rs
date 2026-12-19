use super::*;

const SECRET: &str = "It's a Secret to Everybody";
const BODY: &str = "Hello, World!";
const GITHUB: &str = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";

fn hook(signed: bool) -> Hook {
    Hook {
        token: "a".repeat(TOKEN_CHARS),
        signature: signed.then(|| Signature {
            header: "X-Hub-Signature-256".to_string(),
            secret: SECRET.to_string(),
        }),
    }
}

fn headers(signature: &str) -> Vec<(String, String)> {
    vec![
        ("x-hub-signature-256".to_string(), signature.to_string()),
        ("X-GitHub-Event".to_string(), "push".to_string()),
        ("Authorization".to_string(), "Bearer x".to_string()),
    ]
}

#[test]
fn a_signed_hook_takes_only_a_body_signed_with_its_secret() {
    let given = headers(GITHUB);
    let delivered = Delivered {
        headers: &given,
        body: BODY,
    };
    assert!(signed(&hook(true), &delivered));
    let bare = headers(&GITHUB.replace("sha256=", "").to_ascii_uppercase());
    let bare = Delivered {
        headers: &bare,
        body: BODY,
    };
    assert!(signed(&hook(true), &bare));
    let changed = Delivered {
        headers: &given,
        body: "Hello, World?",
    };
    assert!(!signed(&hook(true), &changed));
    let unsigned = Delivered {
        headers: &[],
        body: BODY,
    };
    assert!(!signed(&hook(true), &unsigned));
    assert!(signed(&hook(false), &unsigned));
}

#[test]
fn a_hook_survives_being_written_and_read_back_and_a_broken_one_says_what_to_fix() {
    for each in [hook(true), hook(false)] {
        assert_eq!(read(&value(&each), "w"), Ok(each));
    }
    let short = json::parse(r#"{"token":"abc"}"#).unwrap();
    assert!(read(&short, "w").unwrap_err().contains("`token` of 32"));
    let token = "b".repeat(TOKEN_CHARS);
    let half = format!(r#"{{"token":"{token}","signature":{{"header":"X-Sig"}}}}"#);
    let half = json::parse(&half).unwrap();
    assert!(read(&half, "w").unwrap_err().contains("its `secret`"));
    assert!(!token_fits(&format!("{token}/..")));
    let address = hooked_at("https://h.example/", "w", &hook(false));
    assert_eq!(
        address,
        format!("https://h.example/hooks/w/{}", "a".repeat(32))
    );
}

#[test]
fn the_event_keeps_the_body_and_plain_headers_and_never_a_credential() {
    let given = headers(GITHUB);
    let body = r#"{"action":"opened","pull_request":{"title":"Fix login"}}"#;
    let delivered = Delivered {
        headers: &given,
        body,
    };
    let event = event(&hook(true), &delivered);
    assert_eq!(
        event,
        r#"{"headers":{"x-github-event":"push"},"body":{"action":"opened","pull_request":{"title":"Fix login"}}}"#
    );
    assert_eq!(heading(body), "Fix login");
    assert_eq!(heading(r#"{"title":"DB down"}"#), "DB down");
    assert_eq!(heading("plain text\nmore"), "plain text");
    assert_eq!(heading(""), "webhook");
    let plain = Delivered {
        headers: &[],
        body: "ping",
    };
    assert_eq!(event_of(&plain), r#"{"headers":{},"body":"ping"}"#);
}

fn event_of(delivered: &Delivered) -> String {
    event(&hook(false), delivered)
}
