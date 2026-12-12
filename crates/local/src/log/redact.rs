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
mod tests;
