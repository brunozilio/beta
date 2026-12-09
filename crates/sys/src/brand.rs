use std::env;
use std::path::Path;
use std::sync::OnceLock;

const DEFAULT: &str = "super";

static NAME: OnceLock<String> = OnceLock::new();
static LABEL: OnceLock<String> = OnceLock::new();

pub fn detect() {
    if let Some(name) = env::args().next().as_deref().and_then(stem) {
        let _ = NAME.set(name.to_string());
    }
}

pub fn name() -> &'static str {
    NAME.get().map_or(DEFAULT, String::as_str)
}

pub fn label(shown: &str) {
    let _ = LABEL.set(shown.to_string());
}

pub fn shown() -> &'static str {
    LABEL.get().map_or_else(name, String::as_str)
}

pub fn shown_title() -> String {
    capitalized(shown())
}

pub fn title() -> String {
    capitalized(name())
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

pub fn folder() -> String {
    format!(".{}", name())
}

fn stem(program: &str) -> Option<&str> {
    Path::new(program)
        .file_stem()?
        .to_str()
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_takes_the_file_name_of_the_program() {
        assert_eq!(stem("/usr/local/bin/acme"), Some("acme"));
        assert_eq!(stem("acme"), Some("acme"));
        assert_eq!(stem(""), None);
    }

    #[test]
    fn defaults_to_super() {
        assert_eq!(name(), "super");
        assert_eq!(title(), "Super");
        assert_eq!(folder(), ".super");
        assert_eq!(shown(), "super");
        assert_eq!(capitalized("assistente"), "Assistente");
    }
}
