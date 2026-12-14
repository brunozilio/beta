use super::*;

fn named(name: &str) -> Option<&'static str> {
    find(name).map(|at| LANGUAGES[at].name)
}

#[test]
fn a_language_is_known_by_its_english_name_its_own_name_or_its_code() {
    for (name, language) in [
        ("Portuguese", "Portuguese"),
        ("português", "Portuguese"),
        (" Brazilian Portuguese ", "Portuguese"),
        ("PT-BR", "Portuguese"),
        ("pt", "Portuguese"),
        ("Spanish", "Spanish"),
        ("Español", "Spanish"),
        ("es-MX", "Spanish"),
        ("français", "French"),
        ("fr", "French"),
        ("Deutsch", "German"),
        ("german", "German"),
        ("italiano", "Italian"),
        ("it", "Italian"),
    ] {
        assert_eq!(named(name), Some(language), "{name}");
    }
}

#[test]
fn english_and_languages_without_a_catalog_are_not_found() {
    for name in ["", "default", "English", "Japanese", "Optional", "item"] {
        assert_eq!(named(name), None, "{name}");
    }
}
