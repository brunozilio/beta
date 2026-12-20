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

const EXACT: [&str; 4] = ["code", "sig", "device_code", "user_code"];

const HARMLESS: [&str; 12] = [
    "accept",
    "accept-encoding",
    "accept-language",
    "cache-control",
    "connection",
    "content-encoding",
    "content-length",
    "content-type",
    "host",
    "idempotency-key",
    "transfer-encoding",
    "user-agent",
];

const DESCRIBING: [&str; 4] = ["_type", "_endpoint", "_expires_in", "_expires_at"];

fn sensitive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace('-', "_");
    if DESCRIBING.iter().any(|suffix| lower.ends_with(suffix)) {
        return false;
    }
    EXACT.contains(&lower.as_str()) || WORDS.iter().any(|word| lower.contains(word))
}

pub fn request_header(name: &str, value: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower == "cookie" {
        let pairs = value.split(';').map(str::trim).map(cookie);
        return pairs.collect::<Vec<_>>().join("; ");
    }
    match HARMLESS.contains(&lower.as_str()) {
        true => value.to_string(),
        false => HIDDEN.to_string(),
    }
}

pub fn response_header(name: &str, value: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower == "set-cookie" {
        return match value.split_once(';') {
            Some((pair, rest)) => format!("{};{rest}", cookie(pair.trim())),
            None => cookie(value.trim()),
        };
    }
    if lower == "location" || lower == "content-location" {
        return url(value);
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
    let (rest, fragment) = parted(address, '#');
    let (base, query) = parted(rest, '?');
    let mut shown = match base.split_once("://") {
        Some((scheme, rest)) => format!("{scheme}://{}", without_user(rest)),
        None => base.to_string(),
    };
    for (mark, part) in [('?', query), ('#', fragment)] {
        if let Some(part) = part {
            shown.push(mark);
            shown.push_str(&pairs(part));
        }
    }
    shown
}

fn parted(text: &str, mark: char) -> (&str, Option<&str>) {
    match text.split_once(mark) {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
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
    let trimmed = shown.trim();
    let form = trimmed.contains('=')
        && !trimmed.chars().any(char::is_whitespace)
        && !trimmed.starts_with(['{', '[']);
    match form {
        true => pairs(trimmed),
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
        Some('{' | '[') => nested(chars),
        None => return,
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

fn nested(chars: &mut Peekable<Chars>) {
    let mut depth = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted(chars);
            }
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
