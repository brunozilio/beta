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
    assert_eq!(code(), "pt");
    assert_eq!(tr("Back"), "Voltar");
    assert_eq!(crate::tr!("{} turned {}", "Advisor", "on"), "Advisor: on");
    assert_eq!(
        translate("The agent replies in Klingon from the next message"),
        "O agente responde em Klingon a partir da próxima mensagem"
    );
    choose("Japanese");
    assert_eq!(code(), "en");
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

#[test]
fn a_text_is_said_in_a_language_of_its_own_whatever_the_interface_speaks() {
    assert_eq!(crate::tr_in("pt", "Password"), "Senha");
    assert_eq!(crate::tr_in("de-DE", "Password"), "Passwort");
    assert_eq!(crate::tr_in("en", "Password"), "Password");
    assert_eq!(crate::known("pt-BR"), Some("pt"));
    assert_eq!(crate::known("en-US"), Some("en"));
    assert_eq!(crate::known("ja"), None);
}

#[test]
fn a_text_is_translated_into_the_language_asked_for_whatever_the_program_speaks() {
    assert_eq!(translate_in("pt", "no such task"), "essa tarefa não existe");
    assert_eq!(translate_in("en", "no such task"), "no such task");
    let named = translate_in("pt", "Branch fix from main in Tasks");
    assert_eq!(named, "Branch fix a partir de main em Tasks");
}

#[test]
fn an_area_gives_its_texts_and_those_of_the_board_s_page_are_never_templates() {
    let texts = area("de", "board");
    assert!(texts.contains(&("New task".to_string(), "Neue Aufgabe".to_string())));
    assert!(area("en", "board").is_empty() && area("de", "nowhere").is_empty());
    assert_eq!(translate_in("de", "Ana formatting"), "Ana formatting");
}

#[test]
fn every_guardrail_has_words_a_person_knows_in_every_language() {
    for language in LANGUAGES {
        let code = language.codes[0];
        for (name, label) in crate::GUARDS {
            assert_ne!(crate::tr_in(code, label), label, "{code} {name}");
        }
        let unknown = "the git guardrail asks: something no catalog holds";
        assert_eq!(crate::reason(code, unknown), None);
    }
}
