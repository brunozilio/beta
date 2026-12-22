mod briefs;
mod catalog;
mod fill;
mod languages;
mod leads;
mod matching;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

pub use briefs::brief;
pub use catalog::parse;
pub use fill::fill;
pub use languages::AREAS;
use languages::LANGUAGES;
pub use leads::GUARDS;

const ENGLISH: usize = usize::MAX;
const NESTING: usize = 3;
const FILLED: &str = "board";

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
        Some(catalog) => {
            let led = leads::led(text).and_then(|_| reason(code(), text));
            led.unwrap_or_else(|| translated(catalog, text, NESTING, &|_| true))
        }
        None => text.to_string(),
    }
}

pub fn translate_in(language: &str, text: &str) -> String {
    match languages::find(language).and_then(catalog) {
        Some(catalog) => translated(catalog, text, NESTING, &|hole| hole.contains(' ')),
        None => text.to_string(),
    }
}

pub fn name(code: &str) -> Option<&'static str> {
    Some(LANGUAGES.get(languages::find(code)?)?.name)
}

pub fn reason(language: &str, text: &str) -> Option<String> {
    let catalog = languages::find(language).and_then(catalog)?;
    let spoken = |hole: &str| hole.contains(' ');
    let whole = |text: &str| {
        let said = translated(catalog, text, NESTING, &spoken);
        (said != text).then_some(said)
    };
    let Some(led) = leads::led(text) else {
        return whole(text);
    };
    let reason = whole(led.reason)?;
    let guard = said(Some(catalog), led.guard);
    Some(fill(said(Some(catalog), led.lead), &[&guard, &reason]))
}

pub fn fits(template: &str, text: &str) -> Option<Vec<String>> {
    matching::captured(template, text)
}

pub fn area(language: &str, name: &str) -> Vec<(String, String)> {
    let at = AREAS.iter().position(|area| *area == name);
    let files = languages::find(language).map(|at| &LANGUAGES[at].files);
    let file = files.zip(at).map(|(files, at)| files[at]);
    file.map(parse).unwrap_or_default()
}

fn translated(
    catalog: &Catalog,
    text: &str,
    depth: usize,
    spoken: &dyn Fn(&str) -> bool,
) -> String {
    if let Some(exact) = catalog.exact.get(text) {
        return exact.clone();
    }
    let Some(deeper) = depth.checked_sub(1) else {
        return text.to_string();
    };
    let inner = |value: &str| match spoken(value) {
        true => translated(catalog, value, deeper, spoken),
        false => value.to_string(),
    };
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
    let theirs: Vec<(String, String)> = theirs.collect();
    let spoken = AREAS.iter().zip(files);
    let spoken = spoken.filter(|(area, _)| **area != FILLED);
    let spoken = spoken.flat_map(|(_, text)| parse(text));
    let told: HashMap<String, String> = theirs.iter().cloned().chain(spoken).collect();
    let mut templates: Vec<(String, String)> = told
        .into_iter()
        .filter(|(english, _)| matching::usable(english))
        .collect();
    templates.sort_by_key(|(english, _)| std::cmp::Reverse(matching::literal_length(english)));
    let all = files.iter().flat_map(|text| parse(text));
    let exact = theirs.into_iter().chain(all).collect();
    Catalog { exact, templates }
}

#[cfg(test)]
mod tests;
