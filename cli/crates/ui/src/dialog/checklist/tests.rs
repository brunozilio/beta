use super::*;
use crate::theme::Level;

fn repositories() -> Dialog {
    Dialog::checklist(
        "Which repositories?",
        &["3 match big-*"],
        &["big-a", "big-b", "big-c"],
        &["Clone", "Cancel"],
    )
}

fn drawn(dialog: &Dialog) -> String {
    dialog.lines(&Theme::new(Level::Plain), 80).join("\n")
}

#[test]
fn every_item_starts_marked_and_the_buttons_sit_below_unmarked() {
    let dialog = repositories();
    let text = drawn(&dialog);
    assert!(text.contains("1. [x] big-a"), "{text}");
    assert!(text.contains("3. [x] big-c"), "{text}");
    assert!(
        text.contains("Clone") && !text.contains("[x] Clone"),
        "{text}"
    );
    assert!(text.contains("space or enter to toggle"), "{text}");
    assert_eq!(dialog.picked(), ["big-a", "big-b", "big-c"]);
}

#[test]
fn space_and_enter_toggle_items_and_enter_on_a_button_answers_it() {
    let mut dialog = repositories();
    assert_eq!(dialog.answer(&Key::Text(" ".into())), None);
    assert_eq!(dialog.answer(&Key::Down), None);
    assert_eq!(dialog.answer(&Key::Enter), None);
    assert_eq!(dialog.picked(), ["big-c"]);
    assert_eq!(dialog.answer(&Key::Down), None);
    assert_eq!(dialog.answer(&Key::Down), None);
    assert_eq!(dialog.answer(&Key::Enter), Some(Some(3)));
}

#[test]
fn clone_waits_while_nothing_is_marked_but_cancel_and_escape_still_answer() {
    let mut dialog = repositories();
    for _ in 0..3 {
        dialog.answer(&Key::Enter);
        dialog.answer(&Key::Down);
    }
    assert!(dialog.picked().is_empty());
    assert_eq!(dialog.answer(&Key::Enter), None);
    assert_eq!(dialog.answer(&Key::Down), None);
    assert_eq!(dialog.answer(&Key::Enter), Some(Some(4)));
    assert_eq!(repositories().answer(&Key::Escape), Some(None));
}

#[test]
fn typing_never_answers_and_a_tap_toggles_an_item_or_presses_a_button() {
    let mut dialog = repositories();
    assert_eq!(dialog.answer(&Key::Text("2".into())), None);
    assert_eq!(dialog.picked().len(), 3);
    let first = dialog.checklist_at(4, 80);
    assert_eq!(first, Some(0));
    assert_eq!(dialog.tap(0), None);
    assert_eq!(dialog.picked(), ["big-b", "big-c"]);
    let clone = dialog.checklist_at(8, 80);
    assert_eq!(clone, Some(3));
    assert_eq!(dialog.tap(3), Some(Some(3)));
}

#[test]
fn the_buttons_stay_in_view_under_a_long_list() {
    let names: Vec<String> = (0..30).map(|at| format!("big-{at}")).collect();
    let items: Vec<&str> = names.iter().map(String::as_str).collect();
    let dialog = Dialog::checklist("Which?", &[], &items, &["Clone", "Cancel"]);
    let text = drawn(&dialog);
    assert!(
        text.contains("Cancel") && !text.contains("big-29"),
        "{text}"
    );
}
