use super::{BEFORE, INTERRUPTED, LOOKS, looked, marked};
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
fn what_agents_kept_for_themselves_before_is_quiet_and_only_a_note_is() {
    let given = r#"{"items":[{"kind":"note","text":"Saved to beta's memory: a; b","memory":{"squad":"beta","facts":["a","b"]}},{"kind":"text","text":"Saved to beta's memory: no"}]}"#;
    for language in ["language=en", "language=pt"] {
        let shown = Showing::asked(language).shown(parsed(given));
        let items = list(&shown, "items");
        assert_eq!(text(&items[0], "about"), "quiet");
        assert_eq!(items[1].get("about"), None);
    }
}

#[test]
fn the_line_of_an_interrupted_turn_is_marked_in_every_language_and_no_other_line_is() {
    let given = format!(
        r#"{{"items":[{{"kind":"console","text":"{INTERRUPTED}","tone":"brief"}},{{"kind":"console","text":"Model set","tone":"print"}},{{"kind":"text","text":"{INTERRUPTED}"}}]}}"#
    );
    for (language, _) in words::catalogs() {
        assert_ne!(words::tr_in(language, INTERRUPTED), INTERRUPTED);
        let shown = Showing::known(language).unwrap().shown(parsed(&given));
        let items = list(&shown, "items");
        assert_eq!(text(&items[0], "about"), "interrupted", "{language}");
        assert!(items[1..].iter().all(|item| item.get("about").is_none()));
    }
    let shown = Showing::asked("language=en").shown(parsed(&given));
    assert_eq!(text(&list(&shown, "items")[0], "about"), "interrupted");
}

#[test]
fn every_kind_of_note_is_known_by_a_sentence_of_its_own() {
    let all = LOOKS.iter().flat_map(|(_, all)| all.iter());
    let all: Vec<&str> = all
        .copied()
        .chain(BEFORE.iter().map(|(_, one)| *one))
        .collect();
    for (at, one) in all.iter().enumerate() {
        assert!(!all[at + 1..].contains(one), "{one}");
    }
}

#[test]
fn each_doubtful_note_has_the_place_it_was_given() {
    for (words, about) in [
        (
            "The context window was nearly full; the older conversation was summarized.",
            "quiet",
        ),
        (
            "Working in a folder of its own, with no repository",
            "quiet",
        ),
        ("The team hook failed at TurnEnd: no such file", "quiet"),
        (
            "the provider is busy. Trying again in 8s (2 of 10).",
            "retry",
        ),
        (
            "Jira answered 404 on /rest/x: gone; check the jira connector in /tools",
            "issue",
        ),
        ("A message arrived from session s-1", "message"),
        ("The background agent explore (Look) asks:", "agent"),
        (
            "Frozen acceptance tests are back as they were: a.ts.",
            "shield",
        ),
        ("the team hook failed: it blocks", ""),
    ] {
        assert_eq!(text(&note(words), "about"), about, "{words}");
    }
}

#[test]
fn the_end_of_a_task_with_no_repository_is_one_word_and_a_mark_given_at_birth_stands() {
    let old = "Finished. With no repository there is no pull request: check the result and move it to Done";
    for words in ["Finished", old] {
        let given = format!(r#"{{"items":[{{"kind":"note","text":"{words}"}}]}}"#);
        let shown = Showing::asked("language=pt").shown(parsed(&given));
        let item = &list(&shown, "items")[0];
        assert_eq!(
            (text(item, "text"), text(item, "about")),
            ("Terminou", "done")
        );
    }
    let mut item = marked("issue", "could not reach the server");
    looked(&mut item);
    assert_eq!(text(&item, "about"), "issue");
    assert_eq!(text(item.get("tracker").unwrap(), "name"), "Jira");
}
