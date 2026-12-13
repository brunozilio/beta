use super::*;
use crate::theme::Level;

fn approval(lines: usize, height: usize) -> Dialog {
    let mut body: Vec<String> = (1..=lines).map(|n| format!("line {n}")).collect();
    body.push(String::new());
    body.push("Do you want to create notes.md?".to_string());
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    Dialog::new("Create file", &body, &["Yes", "No"]).scrolling(0..lines, height)
}

fn drawn(dialog: &Dialog) -> String {
    dialog.lines(&Theme::new(Level::Plain), 60).join("\n")
}

fn shows(text: &str, line: usize) -> bool {
    text.lines().any(|row| {
        row.trim_matches(|c: char| !c.is_alphanumeric() && c != ' ')
            .trim()
            == format!("line {line}")
    })
}

#[test]
fn a_long_file_shows_a_window_of_its_lines_with_the_question_and_choices_below() {
    let dialog = approval(100, 10);
    let text = drawn(&dialog);
    assert!(shows(&text, 1) && shows(&text, 10), "{text}");
    assert!(!shows(&text, 11), "{text}");
    assert!(text.contains("1–10 of 100"), "{text}");
    assert!(text.contains("Do you want to create notes.md?"), "{text}");
    assert!(text.contains("1. Yes"), "{text}");
}

#[test]
fn the_wheel_and_pages_scroll_every_line_while_the_arrows_keep_moving_the_choice() {
    let mut dialog = approval(100, 10);
    drawn(&dialog);
    assert_eq!(dialog.answer(&Key::PageDown), None);
    assert!(shows(&drawn(&dialog), 20));
    assert_eq!(dialog.answer(&Key::WheelDown(0, 0)), None);
    assert!(drawn(&dialog).contains("14–23 of 100"));
    assert_eq!(dialog.answer(&Key::End), None);
    let text = drawn(&dialog);
    assert!(
        shows(&text, 100) && text.contains("91–100 of 100"),
        "{text}"
    );
    assert_eq!(dialog.answer(&Key::Home), None);
    assert!(shows(&drawn(&dialog), 1));
    assert_eq!(dialog.answer(&Key::Down), None);
    assert_eq!(dialog.selected, 1);
    assert_eq!(dialog.answer(&Key::Enter), Some(Some(1)));
}

#[test]
fn a_file_that_fits_shows_whole_and_the_wheel_moves_the_choice() {
    let mut dialog = approval(5, 10);
    let text = drawn(&dialog);
    assert!(shows(&text, 5) && !text.contains("of 5"), "{text}");
    assert_eq!(dialog.answer(&Key::WheelDown(0, 0)), None);
    assert_eq!(dialog.selected, 1);
}
