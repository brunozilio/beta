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
        $crate::tr($text)
    };
    ($text:literal, $($value:expr),+ $(,)?) => {
        $crate::fill(
            $crate::tr($text),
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

pub fn code() -> &'static str {
    let at = CHOSEN.load(Ordering::Relaxed);
    let codes = LANGUAGES.get(at).map(|language| language.codes);
    codes
        .and_then(|codes| codes.first())
        .copied()
        .unwrap_or("en")
}

pub fn known(language: &str) -> Option<&'static str> {
    if language.to_ascii_lowercase().starts_with("en") {
        return Some("en");
    }
    let codes = LANGUAGES.get(languages::find(language)?)?.codes;
    codes.first().copied()
}

pub fn tr(english: &str) -> &str {
    said(chosen(), english)
}

pub fn tr_in<'a>(language: &str, english: &'a str) -> &'a str {
    said(languages::find(language).and_then(catalog), english)
}

fn said<'a>(catalog: Option<&'static Catalog>, english: &'a str) -> &'a str {
    let found = catalog.and_then(|catalog| catalog.exact.get(english));
    found.map_or(english, String::as_str)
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
    catalog(CHOSEN.load(Ordering::Relaxed))
}

fn catalog(at: usize) -> Option<&'static Catalog> {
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
mod tests;
