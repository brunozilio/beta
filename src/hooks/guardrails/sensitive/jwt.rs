use super::scan::Found;
use json::Value;

const LOCAL: [&str; 8] = [
    "localhost",
    "127.",
    "0.0.0.0",
    "example.",
    ".example",
    ".local",
    ".test",
    ".invalid",
];

const PLACEHOLDERS: [&str; 8] = [
    "test",
    "fake",
    "dummy",
    "sample",
    "mock",
    "example",
    "john doe",
    "1234567890",
];

pub fn token(text: &str) -> Option<Found> {
    tokens(text).into_iter().next()
}

pub fn tokens(text: &str) -> Vec<Found> {
    text.split(|letter: char| {
        !(letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-' | '.'))
    })
    .filter_map(real)
    .collect()
}

fn real(word: &str) -> Option<Found> {
    let parts: Vec<&str> = word.split('.').collect();
    let [head, body, signature] = parts.as_slice() else {
        return None;
    };
    if !head.starts_with("eyJ") || !body.starts_with("eyJ") || signature.len() < 16 {
        return None;
    }
    let bytes = encoding::base64::decode(body).ok()?;
    let claims = json::parse(&String::from_utf8(bytes).ok()?).ok()?;
    if claims.get("role").and_then(Value::as_str) == Some("anon") || made_up(&claims) {
        return None;
    }
    let issuer = ["iss", "aud"]
        .iter()
        .find_map(|key| claims.get(key).and_then(Value::as_str));
    let shown = match issuer.map(host) {
        Some(None) => return None,
        Some(Some(host)) => format!("eyJ… ({} characters, issued by {host})", word.len()),
        None => format!("eyJ… ({} characters, no issuer)", word.len()),
    };
    Some(Found {
        label: "JSON Web Token",
        shown,
        value: word.to_string(),
    })
}

fn made_up(claims: &Value) -> bool {
    let Value::Object(pairs) = claims else {
        return false;
    };
    pairs.iter().any(|(_, value)| {
        let said = match value {
            Value::String(text) => text.to_lowercase(),
            other => other.to_json(),
        };
        PLACEHOLDERS.iter().any(|each| said.contains(each))
    })
}

fn host(address: &str) -> Option<String> {
    let rest = match address.split_once("://") {
        Some(("https", rest)) => rest,
        Some(_) => return None,
        None => address,
    };
    let host = rest
        .split(['/', ':'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let local = LOCAL.iter().any(|each| host.contains(each));
    (!host.is_empty() && !local).then_some(host)
}

#[cfg(test)]
mod tests;
