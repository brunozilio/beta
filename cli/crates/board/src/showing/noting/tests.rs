use super::{BEFORE, LOOKS, looked};
use crate::showing::Showing;
use crate::testing::parsed;
use crate::value::{list, text};
use json::Value;

fn note(words: &str) -> Value {
    let mut item = crate::card::spoken("note", words);
    looked(&mut item);
    item
}

#[test]
fn what_the_person_can_do_nothing_about_is_marked_quiet_and_the_rest_by_what_it_tells() {
    for (words, about) in [
        (
            "Background command bg_1 (cd /w\nmake check) exited with status 0. Read its output with TaskOutput if needed.",
            "quiet",
        ),
        (
            "The review map was not kept: none of the files it named is among the task's changes",
            "quiet",
        ),
        (
            "Older tool outputs were hidden to save room; the calls and the answers stay.",
            "quiet",
        ),
        ("Branch fix from origin/main in beta", "branch"),
        (
            "Back to the delivery; the plan accepted before still stands",
            "undo",
        ),
        ("The Jira space must be a key", ""),
    ] {
        assert_eq!(text(&note(words), "about"), about, "{words}");
    }
}

#[test]
fn a_memory_kept_as_text_before_is_told_as_one_in_every_language_and_its_words_stay() {
    let given = r#"{"items":[{"kind":"note","text":"Saved to beta's memory: the `rules` tests need a user"},{"kind":"text","text":"Saved to beta's memory: no"}]}"#;
    for language in ["language=en", "language=pt"] {
        let shown = Showing::asked(language).shown(parsed(given));
        let items = list(&shown, "items");
        let memory = items[0].get("memory").unwrap();
        assert_eq!(text(memory, "squad"), "beta");
        assert_eq!(
            list(memory, "facts"),
            [Value::String("the `rules` tests need a user".into())]
        );
        assert_eq!(items[1].get("memory"), None);
    }
}

#[test]
fn a_memory_that_carries_its_facts_keeps_them() {
    let given = r#"{"kind":"note","text":"Saved to beta's memory: a; b","memory":{"squad":"beta","facts":["a","b"]}}"#;
    let mut item = parsed(given);
    looked(&mut item);
    assert_eq!(list(item.get("memory").unwrap(), "facts").len(), 2);
}

#[test]
fn every_kind_of_note_is_known_by_a_sentence_of_its_own() {
    let all = LOOKS.iter().flat_map(|(_, all)| all.iter());
    let all: Vec<&&str> = all.chain(std::iter::once(&BEFORE)).collect();
    for (at, one) in all.iter().enumerate() {
        assert!(!all[at + 1..].contains(one), "{one}");
        assert!(!one.starts_with("{}"), "{one}");
    }
}
