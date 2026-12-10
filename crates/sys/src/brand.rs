use std::env;
use std::path::Path;
use std::sync::OnceLock;

const DEFAULT: &str = "beta";

static NAME: OnceLock<String> = OnceLock::new();

pub fn detect() {
    if let Some(name) = env::args().next().as_deref().and_then(stem) {
        let _ = NAME.set(name.to_string());
    }
}

pub fn name() -> &'static str {
    NAME.get().map_or(DEFAULT, String::as_str)
}

pub fn title() -> String {
    let mut letters = name().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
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
    fn defaults_to_beta() {
        assert_eq!(name(), "beta");
    }
}
