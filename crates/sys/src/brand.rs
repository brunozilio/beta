use std::sync::OnceLock;

const SOURCE: &str = include_str!(env!(
    "BRAND_TOML",
    "set BRAND_TOML to the path of the program's brand.toml in the [env] table of .cargo/config.toml at the workspace root"
));
const KEY: &[u8] = b"name = \"";
const COAUTHOR_KEY: &[u8] = b"coauthor = \"";
const LONGEST: usize = 32;
const SIGNATURE: usize = 120;
const NAME: &str = value(SOURCE, KEY);
const COAUTHOR: &str = value(SOURCE, COAUTHOR_KEY);

const _: () = assert!(
    valid(NAME.as_bytes()),
    "brand.toml must hold the line name = \"<name>\": a lowercase letter, then lowercase letters, digits or hyphens, 32 at most"
);

const _: () = assert!(
    signature(COAUTHOR.as_bytes()),
    "brand.toml must hold the line coauthor = \"<Name> <<email>>\": a name, a space and an email between < and >, 120 characters at most, without quotes, backslashes, $ or backticks"
);

pub fn name() -> &'static str {
    NAME
}

pub fn title() -> String {
    let mut letters = NAME.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

pub const FOLDER: &str = ".agents";

pub fn home() -> String {
    format!(".{NAME}")
}

pub fn folder() -> String {
    FOLDER.to_string()
}

pub const COAUTHORED: &str = "Co-authored-by";

pub fn coauthor() -> &'static str {
    COAUTHOR
}

pub fn email() -> String {
    let inside = COAUTHOR.rsplit_once('<').map_or("", |(_, rest)| rest);
    inside.trim_end_matches('>').to_string()
}

pub fn trailer() -> String {
    format!("{COAUTHORED}: {COAUTHOR}")
}

pub fn variable(suffix: &str) -> String {
    format!("{}_{suffix}", NAME.to_ascii_uppercase().replace('-', "_"))
}

pub fn fill(text: &str) -> String {
    text.replace("{folder}", &folder()).replace("{name}", NAME)
}

pub fn filled(kept: &'static OnceLock<String>, text: &str) -> &'static str {
    kept.get_or_init(|| fill(text))
}

const fn keyed(bytes: &[u8], start: usize, key: &[u8]) -> bool {
    if start > 0 && bytes[start - 1] != b'\n' {
        return false;
    }
    let mut at = 0;
    while at < key.len() {
        if start + at >= bytes.len() || bytes[start + at] != key[at] {
            return false;
        }
        at += 1;
    }
    true
}

const fn value(source: &'static str, key: &[u8]) -> &'static str {
    let bytes = source.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        if keyed(bytes, start, key) {
            let (_, rest) = bytes.split_at(start + key.len());
            let mut end = 0;
            while end < rest.len() && rest[end] != b'"' {
                end += 1;
            }
            let (name, _) = rest.split_at(end);
            return match core::str::from_utf8(name) {
                Ok(name) => name,
                Err(_) => "",
            };
        }
        start += 1;
    }
    ""
}

const fn valid(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > LONGEST || !name[0].is_ascii_lowercase() {
        return false;
    }
    let mut at = 0;
    while at < name.len() {
        let letter = name[at];
        if !(letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-') {
            return false;
        }
        at += 1;
    }
    true
}

const fn signature(text: &[u8]) -> bool {
    let last = text.len().wrapping_sub(1);
    if text.len() < 5 || text.len() > SIGNATURE || text[0] == b' ' || text[last] != b'>' {
        return false;
    }
    let (mut opened, mut at_sign, mut at) = (0, false, 0);
    while at < text.len() {
        let letter = text[at];
        let forbidden = matches!(letter, b'\'' | b'"' | b'\\' | b'$' | b'`') || letter < b' ';
        if forbidden || (letter == b'>' && at != last) {
            return false;
        }
        if letter == b'<' {
            if opened != 0 || at == 0 || text[at - 1] != b' ' {
                return false;
            }
            opened = at;
        }
        at_sign |= letter == b'@' && opened != 0;
        at += 1;
    }
    opened > 1 && at_sign
}

#[cfg(test)]
mod tests;
