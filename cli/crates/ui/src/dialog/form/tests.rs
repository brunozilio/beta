use super::*;
use crate::theme::{Level, Theme};

fn step(header: &str, choices: &[&str], field: Field) -> Step {
    Step {
        header: header.to_string(),
        title: format!("{header}?"),
        choices: choices
            .iter()
            .map(|label| (label.to_string(), String::new()))
            .collect(),
        field,
        needs: None,
        optional: false,
    }
}

fn drawn(dialog: &Dialog) -> String {
    dialog.lines(&Theme::new(Level::Plain), 80).join("\n")
}

fn typed(dialog: &mut Dialog, text: &str) {
    dialog.answer(&Key::Text(text.to_string()));
}

fn sonar() -> Vec<Step> {
    let mut address = step("Address", &[], Field::Text);
    address.needs = Some((0, "Self-hosted".to_string()));
    vec![
        step("Where", &["Cloud", "Self-hosted"], Field::Pick),
        address,
        step("Token", &[], Field::Secret),
    ]
}

fn stack_and_name() -> Dialog {
    let steps = vec![
        step("Stack", &["Rust", "Go"], Field::Pick),
        step("Name", &[], Field::Text),
    ];
    Dialog::form(steps, "Submit", false)
}

#[test]
fn a_form_shows_its_steps_as_tabs_and_an_answer_moves_to_the_next() {
    let mut form = stack_and_name();
    let text = drawn(&form);
    assert!(text.contains("│  ☐ Stack   ☐ Name  "), "{text}");
    assert!(!text.contains("Submit"), "{text}");
    let top = text.lines().nth(1).unwrap_or_default();
    assert!(!top.contains('←') && !top.contains('→'), "{top}");
    assert!(text.contains("←→ or tab to switch"), "{text}");
    assert_eq!(form.answer(&Key::Text("2".into())), None);
    let text = drawn(&form);
    assert!(text.contains("☒ Stack") && text.contains("Name?"), "{text}");
    typed(&mut form, "ab");
    assert_eq!(form.answer(&Key::Enter), None);
    let text = drawn(&form);
    assert!(
        text.contains("✔ Submit") && text.contains("Review your answers"),
        "{text}"
    );
    assert_eq!(form.answer(&Key::Enter), Some(Some(0)));
    let want = vec![vec!["Go".to_string()], vec!["ab".to_string()]];
    assert_eq!(form.filled(true), Filled::Done(want));
}

#[test]
fn left_moves_the_caret_in_a_field_and_from_its_start_goes_back_keeping_the_answers() {
    let mut form = stack_and_name();
    form.answer(&Key::Text("2".into()));
    typed(&mut form, "ab");
    assert_eq!(form.answer(&Key::Left), None);
    assert_eq!(form.answer(&Key::Left), None);
    assert!(drawn(&form).contains("Name?"));
    assert_eq!(form.answer(&Key::Left), None);
    let text = drawn(&form);
    assert!(
        text.contains("❯ 2. Go") && text.contains("☒ Name"),
        "{text}"
    );
    assert_eq!(form.answer(&Key::Left), None);
    assert!(drawn(&form).contains("Stack?"));
    assert_eq!(form.answer(&Key::Tab), None);
    assert!(drawn(&form).contains("ab"));
    form.answer(&Key::Tab);
    form.answer(&Key::Left);
    assert!(drawn(&form).contains("Name?"));
    form.answer(&Key::Left);
    assert!(drawn(&form).contains("Stack?"), "{}", drawn(&form));
}

#[test]
fn the_arrows_never_stop_in_a_hidden_field() {
    let steps = vec![
        step("E-mail", &[], Field::Text),
        step("Token", &[], Field::Secret),
    ];
    let mut form = Dialog::form(steps, "Connect", false);
    typed(&mut form, "me@x.io");
    form.answer(&Key::Tab);
    typed(&mut form, "sk-123");
    form.answer(&Key::Right);
    assert!(drawn(&form).contains("Review your answers"));
    form.answer(&Key::Left);
    form.answer(&Key::Left);
    assert!(drawn(&form).contains("E-mail?"), "{}", drawn(&form));
}

#[test]
fn a_step_left_empty_cannot_be_passed_and_connect_shows_only_when_all_are_filled() {
    let steps = vec![
        step("E-mail", &[], Field::Text),
        step("Token", &[], Field::Secret),
    ];
    let mut form = Dialog::form(steps, "Connect", true);
    for key in [Key::Tab, Key::Right, Key::Enter] {
        assert_eq!(form.answer(&key), None);
        assert!(drawn(&form).contains("E-mail?"), "{}", drawn(&form));
    }
    typed(&mut form, "me@x.io");
    form.answer(&Key::Tab);
    let text = drawn(&form);
    assert!(
        text.contains("Token?") && !text.contains("Connect"),
        "{text}"
    );
    form.answer(&Key::Tab);
    assert!(drawn(&form).contains("Token?"));
    typed(&mut form, "sk-123");
    assert_eq!(form.answer(&Key::Enter), None);
    let text = drawn(&form);
    assert!(text.contains("✔ Connect"), "{text}");
    assert!(
        text.contains("● E-mail") && text.contains("→ me@x.io"),
        "{text}"
    );
    assert!(
        text.contains("→ [secret]") && !text.contains("sk-123"),
        "{text}"
    );
    form.answer(&Key::Left);
    form.answer(&Key::Left);
    form.answer(&Key::End);
    for _ in 0..7 {
        form.answer(&Key::Backspace);
    }
    form.answer(&Key::Tab);
    let text = drawn(&form);
    assert!(
        text.contains("E-mail?") && !text.contains("Connect"),
        "{text}"
    );
    typed(&mut form, "you@x.io");
    form.answer(&Key::Enter);
    assert!(drawn(&form).contains("✔ Connect"));
    assert_eq!(form.answer(&Key::Text("1".into())), Some(Some(0)));
    let want = vec![vec!["you@x.io".to_string()], vec!["sk-123".to_string()]];
    assert_eq!(form.filled(true), Filled::Done(want));
}

#[test]
fn a_step_that_needs_an_answer_shows_only_after_that_answer() {
    let mut form = Dialog::form(sonar(), "Connect", false);
    assert!(!drawn(&form).contains("Address"));
    form.answer(&Key::Enter);
    let text = drawn(&form);
    assert!(
        !text.contains("Address") && text.contains("Token?"),
        "{text}"
    );
    form.answer(&Key::BackTab);
    form.answer(&Key::Down);
    form.answer(&Key::Enter);
    let text = drawn(&form);
    assert!(
        text.contains("☐ Address") && text.contains("Address?"),
        "{text}"
    );
    typed(&mut form, "https://sonar.x");
    form.answer(&Key::Enter);
    typed(&mut form, "t");
    form.answer(&Key::Enter);
    assert_eq!(form.answer(&Key::Enter), Some(Some(0)));
    let Filled::Done(answers) = form.filled(true) else {
        panic!("the form was not done");
    };
    assert_eq!(answers[0], vec!["Self-hosted".to_string()]);
    assert_eq!(answers[1], vec!["https://sonar.x".to_string()]);
}

#[test]
fn left_on_the_first_step_goes_back_only_when_there_is_somewhere_to_go() {
    let mut stays = Dialog::form(sonar(), "Connect", false);
    assert_eq!(stays.answer(&Key::Left), None);
    assert!(drawn(&stays).contains("Where?"));
    let mut leaves = Dialog::form(sonar(), "Connect", true);
    assert_eq!(leaves.answer(&Key::Left), Some(None));
    assert_eq!(leaves.filled(false), Filled::Back);
    let mut cancelled = Dialog::form(sonar(), "Connect", true);
    assert_eq!(cancelled.answer(&Key::Escape), Some(None));
    assert_eq!(cancelled.filled(false), Filled::Left);
}

#[test]
fn a_single_step_has_no_tabs_and_its_answer_ends_the_form() {
    let steps = vec![step("Stack", &["Rust", "Go"], Field::Open { multi: false })];
    let mut form = Dialog::form(steps, "Submit", false);
    let text = drawn(&form);
    assert!(!text.contains("Submit") && !text.contains('←'), "{text}");
    assert_eq!(form.answer(&Key::Text("r".into())), Some(Some(0)));
    assert_eq!(
        form.filled(true),
        Filled::Done(vec![vec!["Rust".to_string()]])
    );
}

#[test]
fn a_tap_answers_the_step_on_screen_and_moves_on() {
    let steps = vec![
        step("Stack", &["Rust", "Go"], Field::Pick),
        step("Name", &[], Field::Text),
    ];
    let mut form = Dialog::form(steps, "Submit", false);
    let lines = form.lines(&Theme::new(Level::Plain), 40);
    let go = lines.iter().position(|line| line.contains("Go")).unwrap();
    let row = form.choice_at(go, 40).unwrap();
    assert_eq!(form.tap(row), None);
    assert!(drawn(&form).contains("Name?"));
}

#[test]
fn the_caret_of_a_field_in_a_form_sits_below_the_tabs() {
    let steps = vec![
        step("E-mail", &[], Field::Text),
        step("Token", &[], Field::Secret),
    ];
    let mut form = Dialog::form(steps, "Connect", false);
    typed(&mut form, "abc");
    let lines = form.lines(&Theme::new(Level::Plain), 60);
    let (row, column) = form.cursor().unwrap();
    let before: String = lines[row].chars().take(column).collect();
    assert!(before.ends_with("abc"), "{lines:?} {column}");
}

#[test]
fn an_optional_hidden_step_left_empty_still_reaches_the_submit_tab() {
    let mut key = step("Key", &[], Field::Secret);
    key.optional = true;
    let steps = vec![step("Address", &[], Field::Text), key];
    let mut form = Dialog::form(steps, "Connect", false);
    typed(&mut form, "http://localhost:11434/v1");
    form.answer(&Key::Enter);
    assert!(drawn(&form).contains("Key?"), "{}", drawn(&form));
    assert_eq!(form.answer(&Key::Enter), None);
    let text = drawn(&form);
    assert!(
        text.contains("✔ Connect") && text.contains("● Key"),
        "{text}"
    );
    assert_eq!(form.answer(&Key::Enter), Some(Some(0)));
    let want = vec![vec!["http://localhost:11434/v1".to_string()], Vec::new()];
    assert_eq!(form.filled(true), Filled::Done(want));
}
