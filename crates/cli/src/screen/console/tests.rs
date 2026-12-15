use super::*;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use ui::keys::Key;
use ui::terminal::Terminal;

fn offered(ahead: &[Key], guarded: bool) -> Seen {
    let (keys, receiver) = mpsc::channel();
    for key in ahead {
        keys.send(key.clone()).unwrap();
    }
    let term = Terminal::mirror(Vec::new(), 80, 24, receiver);
    let screen = Screen::new(Arc::new(Mutex::new(term)));
    let mut looks = 0;
    let mut changed = || {
        looks += 1;
        looks > 2
    };
    let choices = ["Install", "Not now"];
    let ask = match guarded {
        true => Console::offer,
        false => Console::watch,
    };
    ask(&screen, "Install the server?", &[], &choices, &mut changed).unwrap()
}

#[test]
fn a_dialog_the_program_opens_on_its_own_takes_no_key_typed_before_it() {
    assert_eq!(offered(&[Key::Enter], true), Seen::Changed);
    assert_eq!(offered(&[Key::Text("i".into())], true), Seen::Changed);
    assert_eq!(offered(&[Key::Text("1".into())], true), Seen::Changed);
    assert_eq!(offered(&[Key::Escape], true), Seen::Changed);
}

#[test]
fn a_dialog_the_person_opened_answers_to_its_first_key() {
    assert_eq!(offered(&[Key::Enter], false), Seen::Picked(0));
    assert_eq!(offered(&[Key::Text("n".into())], false), Seen::Picked(1));
}
