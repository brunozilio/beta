use super::{field, object, text};
use encoding::hmac::hmac_sha256;
use json::Value;

pub const TOKEN_CHARS: usize = 32;
pub const LARGEST_BODY: usize = 1_048_576;
const HEADLINE_CHARS: usize = 120;
const WITHHELD: [&str; 5] = ["authorization", "cookie", "signature", "token", "secret"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub token: String,
    pub signature: Option<Signature>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub header: String,
    pub secret: String,
}

pub struct Delivered<'a> {
    pub headers: &'a [(String, String)],
    pub body: &'a str,
}

pub fn token_fits(token: &str) -> bool {
    (TOKEN_CHARS..=64).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub(super) fn read(value: &Value, name: &str) -> Result<Hook, String> {
    let token = field(value, "token").to_string();
    if !token_fits(&token) {
        return Err(format!(
            "the webhook of the watch {name} needs a `token` of {TOKEN_CHARS} to 64 letters, digits, dashes or underscores"
        ));
    }
    let signature = match value.get("signature") {
        None | Some(Value::Null) => None,
        Some(signed) => Some(Signature {
            header: field(signed, "header").trim().to_string(),
            secret: field(signed, "secret").to_string(),
        }),
    };
    let broken = signature
        .as_ref()
        .is_some_and(|signed| signed.header.is_empty() || signed.secret.is_empty());
    if broken {
        return Err(format!(
            "the signature of the watch {name} needs the `header` it comes in and its `secret`"
        ));
    }
    Ok(Hook { token, signature })
}

pub(super) fn value(hook: &Hook) -> Value {
    let signature = hook.signature.as_ref().map_or(Value::Null, |signed| {
        object(vec![
            ("header", text(&signed.header)),
            ("secret", text(&signed.secret)),
        ])
    });
    object(vec![
        ("kind", text("webhook")),
        ("token", text(&hook.token)),
        ("signature", signature),
    ])
}

pub fn hooked_at(url: &str, name: &str, hook: &Hook) -> String {
    format!("{}/hooks/{name}/{}", url.trim_end_matches('/'), hook.token)
}

pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn header<'a>(delivered: &'a Delivered, name: &str) -> Option<&'a str> {
    let found = delivered.headers.iter();
    let mut found = found.filter(|(key, _)| key.eq_ignore_ascii_case(name));
    found.next().map(|(_, value)| value.as_str())
}

pub fn signed(hook: &Hook, delivered: &Delivered) -> bool {
    let Some(signature) = &hook.signature else {
        return true;
    };
    let Some(given) = header(delivered, &signature.header) else {
        return false;
    };
    let given = given.trim();
    let given = given.strip_prefix("sha256=").unwrap_or(given);
    let made = hmac_sha256(signature.secret.as_bytes(), delivered.body.as_bytes());
    let made: String = made.iter().map(|byte| format!("{byte:02x}")).collect();
    same(&given.to_ascii_lowercase(), &made)
}

fn named(value: &Value) -> Option<String> {
    let keys = ["title", "subject", "name", "summary", "message", "text"];
    let own = keys
        .iter()
        .find_map(|key| value.get(key).and_then(Value::as_str));
    let nested = || {
        let inner = value.as_object()?.iter().map(|(_, inner)| inner);
        let mut inner = inner.filter(|inner| inner.as_object().is_some());
        inner.find_map(|inner| {
            keys.iter()
                .find_map(|key| inner.get(key).and_then(Value::as_str))
        })
    };
    own.or_else(nested)
        .map(str::trim)
        .filter(|found| !found.is_empty())
        .map(str::to_string)
}

pub fn heading(body: &str) -> String {
    let parsed = json::parse(body).ok();
    let found = parsed.as_ref().and_then(named);
    let line = found.unwrap_or_else(|| body.lines().next().unwrap_or("").trim().to_string());
    let line: String = line.chars().take(HEADLINE_CHARS).collect();
    match line.is_empty() {
        true => "webhook".to_string(),
        false => line,
    }
}

fn kept(name: &str, hook: &Hook) -> bool {
    let lower = name.to_ascii_lowercase();
    let signature = hook.signature.as_ref();
    let own = signature.is_some_and(|signed| signed.header.eq_ignore_ascii_case(name));
    !own && !WITHHELD.iter().any(|word| lower.contains(word))
}

pub fn event(hook: &Hook, delivered: &Delivered) -> String {
    let headers = delivered.headers.iter();
    let headers = headers.filter(|(name, _)| kept(name, hook));
    let headers = headers.map(|(name, value)| (name.to_ascii_lowercase(), text(value)));
    let body = json::parse(delivered.body).unwrap_or_else(|_| text(delivered.body));
    let value = object(vec![
        ("headers", Value::Object(headers.collect())),
        ("body", body),
    ]);
    value.to_json()
}

#[cfg(test)]
mod tests {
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
}
