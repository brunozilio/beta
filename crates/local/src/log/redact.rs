use std::iter::Peekable;
use std::str::Chars;

const HIDDEN: &str = "[hidden]";

const WORDS: [&str; 12] = [
    "auth",
    "cookie",
    "token",
    "secret",
    "password",
    "passwd",
    "key",
    "session",
    "signature",
    "credential",
    "assertion",
    "csrf",
];

fn sensitive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "code" || WORDS.iter().any(|word| lower.contains(word))
}

pub fn header(name: &str, value: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower == "cookie" {
        let pairs = value.split(';').map(str::trim).map(cookie);
        return pairs.collect::<Vec<_>>().join("; ");
    }
    if lower == "set-cookie" {
        return match value.split_once(';') {
            Some((pair, rest)) => format!("{};{rest}", cookie(pair.trim())),
            None => cookie(value.trim()),
        };
    }
    match sensitive(name) {
        true => HIDDEN.to_string(),
        false => value.to_string(),
    }
}

fn cookie(pair: &str) -> String {
    match pair.split_once('=') {
        Some((name, _)) => format!("{name}={HIDDEN}"),
        None => pair.to_string(),
    }
}

pub fn url(address: &str) -> String {
    let (base, query) = match address.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (address, None),
    };
    let base = match base.split_once("://") {
        Some((scheme, rest)) => format!("{scheme}://{}", without_user(rest)),
        None => base.to_string(),
    };
    match query {
        Some(query) => format!("{base}?{}", pairs(query)),
        None => base,
    }
}

fn without_user(rest: &str) -> String {
    let host_end = rest.find('/').unwrap_or(rest.len());
    match rest[..host_end].rfind('@') {
        Some(at) => format!("{HIDDEN}@{}", &rest[at + 1..]),
        None => rest.to_string(),
    }
}

fn pairs(text: &str) -> String {
    let pair = |pair: &str| match pair.split_once('=') {
        Some((name, _)) if sensitive(name) => format!("{name}={HIDDEN}"),
        _ => pair.to_string(),
    };
    text.split('&').map(pair).collect::<Vec<_>>().join("&")
}

pub fn body(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let shown: String = text
        .chars()
        .map(|c| match c.is_control() && c != '\n' && c != '\t' {
            true => '?',
            false => c,
        })
        .collect();
    let form = !shown.is_empty()
        && shown.contains('=')
        && !shown.chars().any(char::is_whitespace)
        && !shown.starts_with(['{', '[']);
    match form {
        true => pairs(&shown),
        false => scrub(&shown),
    }
}

fn scrub(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c != '"' {
            continue;
        }
        let (name, closed) = quoted(&mut chars);
        out.push_str(&name);
        if !closed {
            break;
        }
        out.push('"');
        if keyed(&mut chars, &mut out) && sensitive(&name) {
            hide_value(&mut chars, &mut out);
        }
    }
    out
}

fn quoted(chars: &mut Peekable<Chars>) -> (String, bool) {
    let mut text = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return (text, true),
            '\\' => {
                text.push(c);
                if let Some(escaped) = chars.next() {
                    text.push(escaped);
                }
            }
            _ => text.push(c),
        }
    }
    (text, false)
}

fn keyed(chars: &mut Peekable<Chars>, out: &mut String) -> bool {
    spaces(chars, out);
    if chars.peek() != Some(&':') {
        return false;
    }
    chars.next();
    out.push(':');
    spaces(chars, out);
    true
}

fn spaces(chars: &mut Peekable<Chars>, out: &mut String) {
    while let Some(&c) = chars.peek().filter(|c| c.is_whitespace()) {
        out.push(c);
        chars.next();
    }
}

fn hide_value(chars: &mut Peekable<Chars>, out: &mut String) {
    match chars.peek() {
        Some('"') => {
            chars.next();
            quoted(chars);
        }
        Some('{' | '[') | None => return,
        Some(_) => {
            let mut scalar = String::new();
            while let Some(&c) = chars
                .peek()
                .filter(|c| !matches!(c, ',' | '}' | ']') && !c.is_whitespace())
            {
                scalar.push(c);
                chars.next();
            }
            if scalar == "null" {
                out.push_str(&scalar);
                return;
            }
        }
    }
    out.push_str(&format!("\"{HIDDEN}\""));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_credential_header_is_hidden_and_a_plain_one_is_kept() {
        assert_eq!(header("Authorization", "Bearer abc"), HIDDEN);
        assert_eq!(header("X-Figma-Token", "figd_1"), HIDDEN);
        assert_eq!(header("DD-API-KEY", "k"), HIDDEN);
        assert_eq!(
            header("Content-Type", "application/json"),
            "application/json"
        );
    }

    #[test]
    fn cookies_keep_their_names_and_attributes_and_lose_their_values() {
        assert_eq!(
            header("Cookie", "figma.session=s1; locale=en"),
            "figma.session=[hidden]; locale=[hidden]"
        );
        assert_eq!(
            header(
                "set-cookie",
                "figma.session=BAh7; domain=.figma.com; path=/; HttpOnly"
            ),
            "figma.session=[hidden]; domain=.figma.com; path=/; HttpOnly"
        );
        assert_eq!(header("Cookie", ""), "");
    }

    #[test]
    fn an_address_hides_its_user_and_its_secret_query_values() {
        assert_eq!(
            url("https://me:pw@host.io/a?fuid=7&access_token=t&code=c"),
            "https://[hidden]@host.io/a?fuid=7&access_token=[hidden]&code=[hidden]"
        );
        assert_eq!(
            url("https://www.figma.com/api/session/app_auth"),
            "https://www.figma.com/api/session/app_auth"
        );
    }

    #[test]
    fn a_json_body_hides_the_values_of_secret_keys_even_when_cut() {
        let whole =
            br#"{"meta":{"id":"abc","g_secret":"g1"},"access_token": "t","expires_in":3600}"#;
        assert_eq!(
            body(whole),
            r#"{"meta":{"id":"abc","g_secret":"[hidden]"},"access_token": "[hidden]","expires_in":3600}"#
        );
        assert_eq!(
            body(br#"{"refresh_token":"r1","api_key":123456,"name":"a \"q\" b"}"#),
            r#"{"refresh_token":"[hidden]","api_key":"[hidden]","name":"a \"q\" b"}"#
        );
        assert_eq!(
            body(br#"{"id":"x","client_secret":"half"#),
            r#"{"id":"x","client_secret":"[hidden]""#
        );
        assert_eq!(body(br#"["token","x"]"#), r#"["token","x"]"#);
        assert_eq!(
            body(br#"{"grantor_session_id":null}"#),
            r#"{"grantor_session_id":null}"#
        );
    }

    #[test]
    fn a_form_body_hides_its_secret_values_and_text_stays_readable() {
        assert_eq!(
            body(b"grant_type=refresh_token&refresh_token=r1&client_id=c"),
            "grant_type=refresh_token&refresh_token=[hidden]&client_id=c"
        );
        assert_eq!(
            body(b"<html>\n\x07blocked</html>"),
            "<html>\n?blocked</html>"
        );
    }
}
