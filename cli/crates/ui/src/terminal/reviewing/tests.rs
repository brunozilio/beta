use super::*;
use crate::keys::Key;
use std::sync::mpsc;
use std::time::Duration;

fn reviewing(ahead: &[Key], keys: &[Key], grace: Duration) -> (Reviewed, Terminal<Vec<u8>>) {
    let (sender, receiver) = mpsc::channel();
    for key in ahead {
        sender.send(key.clone()).unwrap();
    }
    let mut term = Terminal::mirror(Vec::new(), 60, 20, receiver);
    term.motion = false;
    let mut waiting = keys.iter().cloned();
    let mut changed = || match waiting.next() {
        Some(key) => sender.send(key).is_err(),
        None => true,
    };
    let choices = ["Yes, bypass", "Yes, manually"];
    let pages = [(String::new(), "# Plan\n1. step".to_string())];
    let tell = ("Tell what to change", grace);
    let reviewed = term.review(&pages, &choices, tell, &mut changed);
    (reviewed.unwrap(), term)
}

fn answered(keys: &[Key]) -> (Reviewed, Terminal<Vec<u8>>) {
    reviewing(&[], keys, Duration::ZERO)
}

#[test]
fn keys_typed_before_a_plan_review_opens_never_answer_it() {
    let ahead = [Key::Text("1".into()), Key::Enter];
    let (reviewed, _) = reviewing(&ahead, &[], Duration::ZERO);
    assert_eq!(reviewed, Reviewed::Closed);
}

#[test]
fn a_plan_review_ignores_keys_until_its_grace_period_is_over() {
    let early = [Key::Text("2".into()), Key::Enter, Key::Down];
    let (reviewed, _) = reviewing(&[], &early, Duration::from_secs(3600));
    assert_eq!(reviewed, Reviewed::Closed);
    let (reviewed, _) = reviewing(&[], &[Key::Enter], Duration::ZERO);
    assert_eq!(reviewed, Reviewed::Picked(0));
}

#[test]
fn a_letter_never_answers_a_plan_review() {
    let (reviewed, _) = reviewing(&[], &[Key::Text("y".into())], Duration::ZERO);
    assert_eq!(reviewed, Reviewed::Closed);
}

#[test]
fn text_typed_ahead_of_a_plan_review_goes_to_the_input_box() {
    let ahead = [Key::Text("also ".into()), Key::Enter];
    let early = [Key::Text("fix x".into()), Key::Backspace, Key::Enter];
    let (reviewed, term) = reviewing(&ahead, &early, Duration::from_secs(3600));
    assert_eq!(reviewed, Reviewed::Closed);
    assert_eq!(term.line.text, "also fix ");
}

#[test]
fn a_choice_or_what_to_change_comes_back_and_the_panel_closes() {
    let (picked, term) = answered(&[Key::Down, Key::Enter]);
    assert_eq!(picked, Reviewed::Picked(1));
    assert!(term.dialog.is_none());
    let typed = [Key::Text("3".into()), Key::Text("less".into()), Key::Enter];
    assert_eq!(answered(&typed).0, Reviewed::Told("less".to_string()));
    assert_eq!(answered(&[Key::Escape]).0, Reviewed::Closed);
}
