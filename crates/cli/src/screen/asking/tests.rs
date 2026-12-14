use super::*;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;
use ui::keys::Key;

fn asked(choices: &[(String, String)]) -> Step {
    step(&Question {
        header: "Name",
        text: "What name?",
        choices,
        multi: true,
    })
}

#[test]
fn a_question_without_choices_becomes_a_text_field() {
    assert_eq!(asked(&[]).field, Field::Text);
}

#[test]
fn a_question_with_choices_keeps_other_and_its_multi_flag() {
    let choices = [("Scrum".to_string(), String::new())];
    assert_eq!(asked(&choices).field, Field::Open { multi: true });
}

fn reviewing(keys: &[Key]) -> (Verdict, usize) {
    let (sender, receiver) = mpsc::channel();
    for key in keys {
        sender.send(key.clone()).unwrap();
    }
    let term = Terminal::mirror(Vec::new(), 80, 24, receiver);
    let screen = Screen::new(Arc::new(Mutex::new(term)));
    let names = ["default", "accept_edits", "plan", "bypass"];
    let modes = names.map(|name| (name.to_string(), String::new()));
    screen.modes(modes.to_vec()).unwrap();
    let mode = Arc::new(AtomicUsize::new(2));
    screen.follow(Arc::clone(&mode));
    let pages = [(String::new(), "# Plan\n1. step".to_string())];
    let verdict = builtin::tools::review::review(&screen, &pages);
    (verdict, mode.load(Ordering::SeqCst))
}

#[test]
fn an_approved_plan_leaves_plan_mode_for_the_mode_the_person_chose() {
    assert_eq!(reviewing(&[Key::Enter]), (Verdict::Bypass, 3));
    assert_eq!(reviewing(&[Key::Text("2".into())]), (Verdict::Manual, 0));
}

#[test]
fn a_requested_change_or_a_closed_panel_keeps_plan_mode() {
    let typed = [
        Key::Text("3".into()),
        Key::Text("fewer steps".into()),
        Key::Enter,
    ];
    assert_eq!(
        reviewing(&typed),
        (Verdict::Change("fewer steps".to_string()), 2)
    );
    assert_eq!(reviewing(&[Key::Escape]), (Verdict::Dismissed, 2));
}
