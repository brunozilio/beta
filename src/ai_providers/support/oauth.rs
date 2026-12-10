use super::time;
use crate::ai_providers::jv::{Jv, parse};
use json::Value;
use sdk::{Form, Tokens};

pub fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(key, value)| format!("{}={}", escape(key), escape(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(char::from(byte));
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

pub fn component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(char::from(byte)),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' if at + 2 < bytes.len() && hex(&bytes[at + 1..at + 3]).is_some() => {
                out.push(hex(&bytes[at + 1..at + 3]).unwrap_or(0));
                at += 2;
            }
            other => out.push(other),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex(pair: &[u8]) -> Option<u8> {
    let text = std::str::from_utf8(pair).ok()?;
    u8::from_str_radix(text, 16).ok()
}

pub fn query(text: &str) -> Vec<(String, String)> {
    text.trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (unescape(key), unescape(value))
        })
        .collect()
}

pub fn query_value(text: &str, key: &str) -> Option<String> {
    query(text)
        .into_iter()
        .find(|(known, _)| known == key)
        .map(|(_, value)| value)
}

pub fn challenge(verifier: &str) -> String {
    encoding::base64::encode_url(&encoding::sha256::sha256(verifier.as_bytes()))
}

pub fn claims(jwt: &str) -> Option<Value> {
    let payload = jwt.split('.').nth(1)?;
    let bytes = encoding::base64::decode(payload.trim_end_matches('=')).ok()?;
    parse(&String::from_utf8(bytes).ok()?)
}

pub fn account_label(body: &str) -> Option<String> {
    let value = parse(body)?;
    let id = claims(value.text("id_token"));
    let access = claims(value.text("access_token"));
    [Some(&value), id.as_ref(), access.as_ref()]
        .into_iter()
        .flatten()
        .find_map(|found| super::email(found.text("email")))
}

fn account_subject(body: &str) -> Option<String> {
    let value = parse(body)?;
    [
        claims(value.text("id_token")),
        claims(value.text("access_token")),
    ]
    .into_iter()
    .flatten()
    .map(|found| found.text("sub").trim().to_string())
    .find(|subject| !subject.is_empty() && subject.len() <= 256)
}

pub struct Reply<'a> {
    pub status: u16,
    pub body: &'a str,
    pub previous: Option<&'a Tokens>,
    pub email: Option<String>,
    pub now_ms: i64,
}

pub fn standard(reply: &Reply) -> Result<Tokens, String> {
    if reply.status != 200 {
        return Err(format!(
            "token endpoint returned HTTP {}{}; sign in again",
            reply.status,
            refused_because(reply.body)
        ));
    }
    let value = parse(reply.body).ok_or("invalid token response; sign in again")?;
    let access = value.text("access_token");
    if access.is_empty() {
        return Err("token response has no access_token; sign in again".to_string());
    }
    let refresh = match value.text("refresh_token") {
        "" => reply
            .previous
            .map_or("", |previous| previous.refresh_token.as_str()),
        fresh => fresh,
    };
    let lifetime = value
        .number("expires_in")
        .filter(|n| n.fract() == 0.0)
        .unwrap_or(0.0) as i64;
    let at = reply.now_ms + lifetime * 1000;
    let told = reply
        .email
        .as_deref()
        .filter(|email| email.contains('@'))
        .map(|email| email.trim().to_string());
    Ok(Tokens {
        access_token: access.to_string(),
        refresh_token: refresh.to_string(),
        account_id: String::new(),
        expires_at: time::valid(at).then(|| time::saved(at)),
        email: told
            .or_else(|| account_label(reply.body))
            .or_else(|| reply.previous.and_then(|p| p.email.clone())),
        subject: account_subject(reply.body)
            .or_else(|| reply.previous.and_then(|p| p.subject.clone())),
        client: None,
    })
}

pub fn later(now_ms: i64, seconds: i64) -> Option<String> {
    let at = now_ms + seconds * 1000;
    time::valid(at).then(|| time::shown(at))
}

fn refused_because(body: &str) -> String {
    let Some(value) = parse(body) else {
        return String::new();
    };
    let error = value.get("error");
    let said = [
        value.text("error_description"),
        error
            .and_then(|error| error.get("message"))
            .and_then(Value::as_str)
            .unwrap_or_default(),
        error.and_then(Value::as_str).unwrap_or_default(),
    ];
    let first = said
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_default();
    let kept: String = first.chars().take(200).collect();
    if kept.is_empty() {
        String::new()
    } else {
        format!(" ({kept})")
    }
}

pub fn json_request(url: &str, body: Value) -> Form {
    Form {
        url: url.to_string(),
        content_type: "application/json",
        body: body.to_json(),
        headers: Vec::new(),
    }
}

pub fn form_request(url: &str, pairs: &[(&str, &str)]) -> Form {
    Form {
        url: url.to_string(),
        content_type: "application/x-www-form-urlencoded",
        body: form(pairs),
        headers: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Reply, challenge, claims, form, query, standard};
    use sdk::Tokens;

    #[test]
    fn forms_escape_like_the_url_search_params_of_a_browser() {
        assert_eq!(
            form(&[("scope", "user:profile user:inference"), ("a", "b&c")]),
            "scope=user%3Aprofile+user%3Ainference&a=b%26c"
        );
        assert_eq!(
            query("?code=c%20d&state=r2x32&flag"),
            vec![
                ("code".into(), "c d".into()),
                ("state".into(), "r2x32".into()),
                ("flag".into(), String::new())
            ]
        );
    }

    #[test]
    fn the_pkce_challenge_is_the_url_safe_sha256_of_the_verifier() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_token_answer_keeps_the_previous_refresh_token_and_reads_the_email_from_the_claims() {
        let body = r#"{"access_token":"a","expires_in":3600,"id_token":"x.eyJlbWFpbCI6ImFAYi5jIiwic3ViIjoidTEifQ.y"}"#;
        let previous = Tokens {
            refresh_token: "old".into(),
            ..Tokens::default()
        };
        let tokens = standard(&Reply {
            status: 200,
            body,
            previous: Some(&previous),
            email: None,
            now_ms: 0,
        });
        let tokens = tokens.unwrap_or_default();
        assert_eq!(
            (tokens.refresh_token.as_str(), tokens.expires_at.as_deref()),
            ("old", Some("1970-01-01T01:00:00Z"))
        );
        assert_eq!(
            (tokens.email.as_deref(), tokens.subject.as_deref()),
            (Some("a@b.c"), Some("u1"))
        );
        assert!(
            standard(&Reply {
                status: 400,
                body,
                previous: None,
                email: None,
                now_ms: 0
            })
            .is_err()
        );
        assert!(claims("nope").is_none());
    }

    #[test]
    fn a_refused_token_request_says_why_in_a_short_line() {
        let refused = |status: u16, body: &str| {
            standard(&Reply {
                status,
                body,
                previous: None,
                email: None,
                now_ms: 0,
            })
            .err()
            .unwrap_or_default()
        };
        let limited = r#"{"error":{"type":"rate_limit_error","message":"Rate limited. Please try again later."}}"#;
        assert_eq!(
            refused(429, limited),
            "token endpoint returned HTTP 429 (Rate limited. Please try again later.); sign in again"
        );
        let grant = r#"{"error":"invalid_grant","error_description":"Invalid 'code' in request."}"#;
        assert!(refused(400, grant).contains("(Invalid 'code' in request.)"));
        assert_eq!(
            refused(502, "<html>"),
            "token endpoint returned HTTP 502; sign in again"
        );
    }
}
