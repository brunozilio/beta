mod catalog;
mod fill;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use catalog::parse;
pub use fill::fill;

const PORTUGUESE: [&str; 5] = [
    include_str!("portuguese/ui_terminal.tsv"),
    include_str!("portuguese/ui_screens.tsv"),
    include_str!("portuguese/commands_services.tsv"),
    include_str!("portuguese/commands_views.tsv"),
    include_str!("portuguese/cli.tsv"),
];
const PORTUGUESE_NAMES: [&str; 4] = ["pt", "pt-br", "pt-pt", "brazilian"];
const PORTUGUESE_STEM: &str = "portug";

static SPEAKING_PORTUGUESE: AtomicBool = AtomicBool::new(false);
static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();

#[macro_export]
macro_rules! tr {
    ($text:literal) => {
        $crate::words::tr($text)
    };
    ($text:literal, $($value:expr),+ $(,)?) => {
        $crate::words::fill(
            $crate::words::tr($text),
            &[$(&$value as &dyn ::std::fmt::Display),+],
        )
    };
}

#[macro_export]
macro_rules! drawn {
    ($text:literal) => {
        $text
    };
}

pub fn choose(language: &str) {
    SPEAKING_PORTUGUESE.store(is_portuguese(language), Ordering::Relaxed);
}

pub fn tr(english: &str) -> &str {
    if !SPEAKING_PORTUGUESE.load(Ordering::Relaxed) {
        return english;
    }
    portuguese(english).unwrap_or(english)
}

pub fn portuguese(english: &str) -> Option<&'static str> {
    catalog().get(english).map(String::as_str)
}

pub fn catalog() -> &'static HashMap<String, String> {
    CATALOG.get_or_init(|| PORTUGUESE.iter().flat_map(|text| parse(text)).collect())
}

fn is_portuguese(language: &str) -> bool {
    let name = language.trim().to_lowercase();
    name.contains(PORTUGUESE_STEM) || PORTUGUESE_NAMES.contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_is_known_by_its_name_in_either_language_and_by_its_code() {
        for name in [
            "Portuguese",
            "português",
            " Brazilian Portuguese ",
            "PT-BR",
            "pt",
        ] {
            assert!(is_portuguese(name), "{name}");
        }
        for name in ["", "default", "English", "Spanish", "Optional"] {
            assert!(!is_portuguese(name), "{name}");
        }
    }

    #[test]
    fn a_text_without_a_translation_is_shown_as_it_is() {
        assert_eq!(tr("no such text anywhere"), "no such text anywhere");
    }

    #[test]
    fn choosing_portuguese_translates_and_any_other_language_goes_back_to_english() {
        choose("Portuguese");
        assert_eq!(tr("Back"), "Voltar");
        assert_eq!(crate::tr!("{} turned {}", "Advisor", "on"), "Advisor: on");
        choose("Spanish");
        assert_eq!(tr("Back"), "Back");
        choose("default");
        assert_eq!(tr("Back"), "Back");
    }

    #[test]
    fn every_catalog_file_parses_without_a_broken_line() {
        for text in PORTUGUESE {
            for (at, line) in text.lines().enumerate() {
                assert!(
                    line.is_empty() || line.split('\t').count() == 2,
                    "line {} is not `english<TAB>portuguese`: {line:?}",
                    at + 1
                );
            }
        }
    }

    #[test]
    fn no_english_text_is_translated_twice_in_different_ways() {
        let mut seen: HashMap<String, String> = HashMap::new();
        for text in PORTUGUESE {
            for (english, portuguese) in parse(text) {
                if let Some(before) = seen.insert(english.clone(), portuguese.clone()) {
                    assert_eq!(before, portuguese, "{english:?} has two translations");
                }
            }
        }
    }
}
