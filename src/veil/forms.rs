use encoding::base64;
use json::Value;

const SHORTEST: usize = 8;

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

fn escaped(value: &str) -> String {
    let quoted = Value::String(value.to_string()).to_json();
    quoted.trim_matches('"').to_string()
}

fn padded(text: &str) -> String {
    let missing = (4 - text.len() % 4) % 4;
    format!("{text}{}", "=".repeat(missing))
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
        escaped(value),
    ];
    let mut kept: Vec<String> = Vec::new();
    for form in all {
        if form != value && form.len() >= SHORTEST && !kept.contains(&form) {
            kept.push(form);
        }
    }
    kept
}

#[cfg(test)]
mod tests;
