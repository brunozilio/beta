const SCHEME: &str = "file://";
const KEPT: &[u8] = b"-._~/";

pub fn from_path(path: &str) -> String {
    let mut uri = SCHEME.to_string();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || KEPT.contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

fn hex(pair: &[u8]) -> Option<u8> {
    let text = std::str::from_utf8(pair).ok()?;
    u8::from_str_radix(text, 16).ok()
}

pub fn to_path(uri: &str) -> Option<String> {
    let encoded = uri.strip_prefix(SCHEME)?.as_bytes();
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut at = 0;
    while let Some(&byte) = encoded.get(at) {
        match encoded.get(at + 1..at + 3).and_then(hex) {
            Some(decoded) if byte == b'%' => {
                bytes.push(decoded);
                at += 3;
            }
            _ => {
                bytes.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(bytes).ok()
}

pub fn inside<'a>(root: &str, path: &'a str) -> Option<&'a str> {
    path.strip_prefix(root.trim_end_matches('/'))?
        .strip_prefix('/')
}

pub fn shown(root: &str, uri: &str) -> String {
    match to_path(uri) {
        Some(path) => inside(root, &path).unwrap_or(&path).to_string(),
        None => uri.to_string(),
    }
}

#[cfg(test)]
mod tests;
