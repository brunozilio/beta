use super::{found, plain};
use crate::card::{Card, item, spoken};
use crate::value::string;

fn card() -> Card {
    let mut card = Card::blank("c1", vec![("title", string("Ordem das tarefas"))]);
    card.push(spoken("user", "Resolva a edição\ndo conflito"));
    let secret = vec![("name", string("Bash")), ("output", string("tokenvalue"))];
    card.push(item("tool", secret));
    card
}

fn hit(words: &str) -> Option<String> {
    found(&card(), &plain(words))
}

#[test]
fn a_search_finds_the_title_and_the_conversation_whatever_the_case_and_accents() {
    assert_eq!(hit("ORDEM"), Some(String::new()));
    assert_eq!(
        hit("edicao do"),
        Some("Resolva a edição do conflito".into())
    );
    assert_eq!(hit("nothing here"), None);
}

#[test]
fn a_search_never_reads_what_a_command_printed() {
    assert_eq!(hit("tokenvalue"), None);
}

#[test]
fn a_long_message_shows_only_the_words_around_what_was_found() {
    let mut card = card();
    let long = format!("{} needle {}", "a ".repeat(200), "b ".repeat(200));
    card.push(spoken("text", &long));
    let said = found(&card, &plain("needle")).unwrap_or_default();
    assert!(said.starts_with('…') && said.ends_with('…') && said.contains("needle"));
    assert!(said.chars().count() < 160);
}
