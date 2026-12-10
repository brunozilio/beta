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
mod tests {
    use super::*;

    #[test]
    fn a_path_becomes_a_file_uri_and_back_with_odd_characters_escaped() {
        let path = "/work/my app/Ação#1.java";
        let uri = from_path(path);
        assert_eq!(uri, "file:///work/my%20app/A%C3%A7%C3%A3o%231.java");
        assert_eq!(to_path(&uri).as_deref(), Some(path));
        assert_eq!(to_path("file:///c%3A/x").as_deref(), Some("/c:/x"));
        assert_eq!(to_path("jdt://contents/rt.jar/String.class"), None);
    }

    #[test]
    fn a_location_is_shown_relative_to_the_workspace_when_it_is_inside() {
        assert_eq!(shown("/work", "file:///work/src/A.java"), "src/A.java");
        assert_eq!(shown("/work/", "file:///work/src/A.java"), "src/A.java");
        assert_eq!(
            shown("/work", "file:///workshop/B.java"),
            "/workshop/B.java"
        );
        assert_eq!(
            shown("/work", "jdt://x/String.class"),
            "jdt://x/String.class"
        );
    }
}
