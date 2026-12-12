use std::sync::OnceLock;

const SOURCE: &str = include_str!("../../../brand.toml");
const KEY: &[u8] = b"name = \"";
const LONGEST: usize = 32;
const NAME: &str = value(SOURCE);

const _: () = assert!(
    valid(NAME.as_bytes()),
    "brand.toml must hold the line name = \"<name>\": a lowercase letter, then lowercase letters, digits or hyphens, 32 at most"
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

pub fn email() -> String {
    format!("{NAME}@agent.invalid")
}

pub fn trailer() -> String {
    format!("{COAUTHORED}: {} <{}>", title(), email())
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

const fn keyed(bytes: &[u8], start: usize) -> bool {
    if start > 0 && bytes[start - 1] != b'\n' {
        return false;
    }
    let mut at = 0;
    while at < KEY.len() {
        if start + at >= bytes.len() || bytes[start + at] != KEY[at] {
            return false;
        }
        at += 1;
    }
    true
}

const fn value(source: &'static str) -> &'static str {
    let bytes = source.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        if keyed(bytes, start) {
            let (_, rest) = bytes.split_at(start + KEY.len());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_name_from_its_own_line() {
        assert_eq!(value("name = \"acme\"\n"), "acme");
        assert_eq!(value("title = \"x\"\nname = \"acme-2\"\n"), "acme-2");
        assert_eq!(value("surname = \"acme\"\n"), "");
        assert_eq!(value(""), "");
    }

    #[test]
    fn takes_only_a_name_that_fits_a_folder_a_variable_and_a_link() {
        assert!(valid(b"acme"));
        assert!(valid(b"acme-2"));
        for wrong in ["", "Acme", "2acme", "ac me", "acme.", "acme/x", "-acme"] {
            assert!(!valid(wrong.as_bytes()), "{wrong}");
        }
        assert!(!valid("a".repeat(LONGEST + 1).as_bytes()));
    }

    #[test]
    fn the_brand_file_names_a_valid_brand() {
        assert!(valid(name().as_bytes()));
        assert_eq!(home(), format!(".{}", name()));
        assert_eq!(folder(), ".agents");
        assert!(title().to_lowercase() == name());
        assert_eq!(
            trailer(),
            format!("Co-authored-by: {} <{}@agent.invalid>", title(), name())
        );
    }

    #[test]
    fn makes_the_variables_and_fills_a_text_from_the_name() {
        let upper = name().to_ascii_uppercase().replace('-', "_");
        assert_eq!(variable("HOME"), format!("{upper}_HOME"));
        assert_eq!(
            fill("{folder}/worktrees and {name}.task.id"),
            format!("{}/worktrees and {}.task.id", folder(), name())
        );
        static KEPT: OnceLock<String> = OnceLock::new();
        assert_eq!(filled(&KEPT, "{folder}"), folder());
        assert_eq!(filled(&KEPT, "ignored once filled"), folder());
    }
}
