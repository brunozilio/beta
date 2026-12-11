mod catalog;
mod fill;
mod languages;
mod matching;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

pub use catalog::parse;
pub use fill::fill;
pub use languages::AREAS;
use languages::LANGUAGES;

const ENGLISH: usize = usize::MAX;
const NESTING: usize = 3;

struct Catalog {
    exact: HashMap<String, String>,
    templates: Vec<(String, String)>,
}

static CHOSEN: AtomicUsize = AtomicUsize::new(ENGLISH);
static CATALOGS: [OnceLock<Catalog>; LANGUAGES.len()] =
    [const { OnceLock::new() }; LANGUAGES.len()];
static ADDED: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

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
    let found = languages::find(language).unwrap_or(ENGLISH);
    CHOSEN.store(found, Ordering::Relaxed);
}

pub fn tr(english: &str) -> &str {
    match chosen() {
        Some(catalog) => catalog.exact.get(english).map_or(english, String::as_str),
        None => english,
    }
}

pub fn translate(text: &str) -> String {
    match chosen() {
        Some(catalog) => translated(catalog, text, NESTING),
        None => text.to_string(),
    }
}

fn translated(catalog: &Catalog, text: &str, depth: usize) -> String {
    if let Some(exact) = catalog.exact.get(text) {
        return exact.clone();
    }
    let Some(deeper) = depth.checked_sub(1) else {
        return text.to_string();
    };
    let inner = |value: &str| translated(catalog, value, deeper);
    catalog
        .templates
        .iter()
        .find_map(|(english, said)| matching::refill(english, said, text, &inner))
        .unwrap_or_else(|| text.to_string())
}

pub fn catalogs() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    LANGUAGES
        .iter()
        .map(|language| {
            let files = AREAS.iter().copied().zip(language.files).collect();
            (language.name, files)
        })
        .collect()
}

pub fn add(language: &str, text: &str) -> Result<(), String> {
    let at = languages::find(language)
        .ok_or_else(|| format!("{language} is not a language this program speaks"))?;
    if CATALOGS[at].get().is_some() {
        return Err(format!(
            "the {language} texts are already in use; add a plugin's texts before choosing the language"
        ));
    }
    ADDED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((at, text.to_string()));
    Ok(())
}

fn chosen() -> Option<&'static Catalog> {
    let at = CHOSEN.load(Ordering::Relaxed);
    let language = LANGUAGES.get(at)?;
    Some(CATALOGS[at].get_or_init(|| built(at, &language.files)))
}

fn built(at: usize, files: &[&str]) -> Catalog {
    let added = ADDED.lock().unwrap_or_else(PoisonError::into_inner);
    let theirs = added.iter().filter(|(language, _)| *language == at);
    let theirs = theirs.flat_map(|(_, text)| parse(text));
    let exact: HashMap<String, String> = theirs
        .chain(files.iter().flat_map(|text| parse(text)))
        .collect();
    let mut templates: Vec<(String, String)> = exact
        .iter()
        .filter(|(english, _)| matching::usable(english))
        .map(|(english, translated)| (english.clone(), translated.clone()))
        .collect();
    templates.sort_by_key(|(english, _)| std::cmp::Reverse(matching::literal_length(english)));
    Catalog { exact, templates }
}

#[cfg(test)]
mod tests {
    use super::*;

    static SPEAKING: Mutex<()> = Mutex::new(());

    #[test]
    fn a_plugin_brings_its_own_texts_and_never_replaces_the_program_s() {
        let _speaking = SPEAKING.lock().unwrap_or_else(PoisonError::into_inner);
        add(
            "Italian",
            "Plugin hello\tCiao dal plugin\nNo\tsovrascritto\n",
        )
        .unwrap();
        assert!(add("Klingon", "a\tb\n").is_err());
        choose("Italian");
        assert_eq!(translate("Plugin hello"), "Ciao dal plugin");
        assert_ne!(translate("No"), "sovrascritto");
        assert!(add("Italian", "late\ttardi\n").is_err());
        choose("English");
    }

    #[test]
    fn a_text_without_a_translation_is_shown_as_it_is() {
        assert_eq!(tr("no such text anywhere"), "no such text anywhere");
        assert_eq!(translate("no such text anywhere"), "no such text anywhere");
    }

    #[test]
    fn the_chosen_language_translates_and_any_other_goes_back_to_english() {
        let _speaking = SPEAKING.lock().unwrap_or_else(PoisonError::into_inner);
        choose("Portuguese");
        assert_eq!(tr("Back"), "Voltar");
        assert_eq!(crate::tr!("{} turned {}", "Advisor", "on"), "Advisor: on");
        assert_eq!(
            translate("The agent replies in Klingon from the next message"),
            "O agente responde em Klingon a partir da próxima mensagem"
        );
        choose("Japanese");
        assert_eq!(tr("Back"), "Back");
        choose("default");
        assert_eq!(tr("Back"), "Back");
    }

    #[test]
    fn every_catalog_file_parses_without_a_broken_line() {
        for (language, files) in catalogs() {
            for (area, text) in files {
                for (at, line) in text.lines().enumerate() {
                    assert!(
                        line.is_empty() || line.split('\t').count() == 2,
                        "{language}/{area}.tsv line {} is not `english<TAB>translation`: {line:?}",
                        at + 1
                    );
                }
            }
        }
    }

    #[test]
    fn no_english_text_is_translated_twice_in_different_ways() {
        for (language, files) in catalogs() {
            let mut seen: HashMap<String, String> = HashMap::new();
            let entries = files.iter().flat_map(|(_, text)| parse(text));
            for (english, translated) in entries {
                let before = seen.insert(english.clone(), translated.clone());
                let same = before.as_ref().is_none_or(|before| *before == translated);
                assert!(same, "{english:?} has two {language} translations");
            }
        }
    }
}
