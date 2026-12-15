use super::Closed;
use crate::dialog::Dialog;
use crate::keys::Key;

fn settings(values: [&str; 3]) -> Dialog {
    Dialog::new("Settings", &[], &values)
}

#[test]
fn a_list_opened_again_starts_on_the_choice_it_was_left_on_even_when_its_labels_changed() {
    let mut closed = Closed::default();
    let mut left = settings(["Advisor  off", "Insights  off", "Back"]);
    left.answer(&Key::Down);
    closed.remember(Some(&left));
    let mut again = settings(["Advisor  off", "Insights  on", "Back"]);
    closed.restore(&mut again);
    assert_eq!(again.selected, 1);
}

#[test]
fn a_list_with_another_title_or_another_number_of_choices_starts_at_the_top() {
    let mut closed = Closed::default();
    let mut left = settings(["a", "b", "c"]);
    left.answer(&Key::Down);
    closed.remember(Some(&left));
    let mut other = Dialog::new("Language", &[], &["a", "b", "c"]);
    closed.restore(&mut other);
    let mut shorter = Dialog::new("Settings", &[], &["a", "b"]);
    closed.restore(&mut shorter);
    assert_eq!((other.selected, shorter.selected), (0, 0));
    closed.forget();
    let mut later = settings(["a", "b", "c"]);
    closed.restore(&mut later);
    assert_eq!(later.selected, 0);
}

#[test]
fn a_choice_found_by_searching_is_remembered_as_the_choice_not_the_row() {
    let mut closed = Closed::default();
    let mut left = settings(["alpha", "demo", "gamma"]).searchable(Vec::new());
    left.answer(&Key::Text("gam".to_string()));
    closed.remember(Some(&left));
    let mut again = settings(["alpha", "demo", "gamma"]).searchable(Vec::new());
    closed.restore(&mut again);
    assert_eq!(again.selected, 2);
}
