use encoding::base64;
use json::Value;

const SHORTEST: usize = 8;
const GROUP: usize = 3;
const MIXED: [usize; GROUP] = [0, 2, 3];

fn percent(value: &str, upper: bool) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
    let escaped = |byte: u8| match (plain(byte), upper) {
        (true, _) => char::from(byte).to_string(),
        (false, true) => format!("%{byte:02X}"),
        (false, false) => format!("%{byte:02x}"),
    };
    value.bytes().map(escaped).collect()
}

fn hex(value: &str) -> String {
    value.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn upper(value: &str) -> String {
    value.bytes().map(|byte| format!("{byte:02X}")).collect()
}

fn escaped(value: &str) -> String {
    let quoted = Value::String(value.to_string()).to_json();
    quoted.trim_matches('"').to_string()
}

fn padded(text: &str) -> String {
    let missing = (4 - text.len() % 4) % 4;
    format!("{text}{}", "=".repeat(missing))
}

fn inside(value: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (before, mixed_before) in MIXED.into_iter().enumerate() {
        let mut bytes = vec![0; before];
        bytes.extend(value.bytes());
        let mixed = if bytes.len().is_multiple_of(GROUP) {
            0
        } else {
            1
        };
        for encoded in [base64::encode(&bytes), base64::encode_url(&bytes)] {
            let whole = encoded.trim_end_matches('=');
            let stable = whole.get(mixed_before..whole.len() - mixed);
            found.extend(stable.map(str::to_string));
        }
    }
    found
}

pub fn forms(value: &str) -> Vec<String> {
    let standard = base64::encode(value.as_bytes());
    let line = base64::encode(format!("{value}\n").as_bytes());
    let url = base64::encode_url(value.as_bytes());
    let all = [
        standard.trim_end_matches('=').to_string(),
        standard,
        line.trim_end_matches('=').to_string(),
        line,
        padded(&url),
        url,
        percent(value, true),
        percent(value, false),
        hex(value),
        upper(value),
        escaped(value),
    ];
    let mut kept: Vec<String> = Vec::new();
    for form in all.into_iter().chain(inside(value)) {
        if form != value && form.len() >= SHORTEST && !kept.contains(&form) {
            kept.push(form);
        }
    }
    kept
}

fn bases(value: &str) -> Vec<String> {
    let direct = [
        percent(value, true),
        percent(value, false),
        hex(value),
        upper(value),
        escaped(value),
    ];
    let mut kept: Vec<String> = Vec::new();
    for form in inside(value).into_iter().chain(direct) {
        if form != value && !kept.contains(&form) {
            kept.push(form);
        }
    }
    kept
}

pub fn deeper(value: &str) -> Vec<String> {
    let known = forms(value);
    let mut kept: Vec<String> = Vec::new();
    for inner in bases(value) {
        let direct = [
            percent(&inner, true),
            percent(&inner, false),
            hex(&inner),
            upper(&inner),
        ];
        for form in inside(&inner).into_iter().chain(direct) {
            let fresh = form != inner && !known.contains(&form) && !kept.contains(&form);
            if fresh && form.len() >= SHORTEST {
                kept.push(form);
            }
        }
    }
    kept
}

#[cfg(test)]
mod tests;
