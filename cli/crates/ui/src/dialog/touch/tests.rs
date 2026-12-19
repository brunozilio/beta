use super::*;
use crate::theme::{Level, Theme};

fn line_of(dialog: &Dialog, text: &str) -> usize {
    let lines = dialog.lines(&Theme::new(Level::Plain), 40);
    lines.iter().position(|line| line.contains(text)).unwrap()
}

#[test]
fn a_tap_on_a_choice_picks_it_and_a_tap_elsewhere_finds_none() {
    let mut dialog = Dialog::new("Allow this tool call?", &["Bash", "  ls"], &["Yes", "No"]);
    let no = line_of(&dialog, "No");
    assert_eq!(dialog.choice_at(no, 40), Some(1));
    assert_eq!(dialog.choice_at(line_of(&dialog, "Bash"), 40), None);
    assert_eq!(dialog.tap(1), Some(Some(1)));
}

#[test]
fn a_hint_line_belongs_to_its_choice_and_other_waits_for_typing() {
    let mut dialog =
        Dialog::new("Pick", &[], &["Red", "Blue"]).open_ended(&["warm", "cold"], false);
    let cold = line_of(&dialog, "cold");
    assert_eq!(dialog.choice_at(cold, 40), Some(1));
    let other = line_of(&dialog, "Other");
    assert_eq!(dialog.choice_at(other, 40), Some(2));
    assert_eq!(dialog.tap(2), None);
    assert!(dialog.on_other());
}

#[test]
fn a_tap_toggles_a_choice_of_many_and_a_swipe_moves_the_selection() {
    let mut dialog = Dialog::new("Pick", &[], &["Red", "Blue"]).open_ended(&[], true);
    assert_eq!(dialog.tap(1), None);
    dialog.answer(&Key::Enter);
    assert_eq!(dialog.picked(), vec!["Blue".to_string()]);
    let mut list = Dialog::new("Pick", &[], &["Red", "Blue", "Green"]);
    list.answer(&Key::WheelDown(0, 0));
    list.answer(&Key::WheelDown(0, 0));
    assert_eq!(list.selected, 2);
    list.answer(&Key::WheelUp(0, 0));
    assert_eq!(list.selected, 1);
}
