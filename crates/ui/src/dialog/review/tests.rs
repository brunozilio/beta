use super::*;
use crate::theme::Level;

const PLAN: &str = "# Rules\n\nRun `npm test` before a push.";

fn review(plan: &str) -> Dialog {
    Dialog::review(
        &Theme::new(Level::Plain),
        &[(String::new(), plan.to_string())],
        &["Yes, bypass", "Yes, manually"],
        "Tell what to change",
    )
}

fn drawn(dialog: &Dialog, rows: usize) -> Vec<String> {
    dialog.review_lines(&Theme::new(Level::Plain), 60, rows)
}

#[test]
fn the_plan_is_shown_whole_above_the_fixed_choices() {
    let dialog = review(PLAN);
    let text = drawn(&dialog, 40).join("\n");
    assert!(text.contains("Ready to go ahead?"), "{text}");
    assert!(!text.contains("Here is the plan"), "{text}");
    assert!(
        text.contains("Rules") && !text.contains("# Rules"),
        "{text}"
    );
    assert!(text.contains("Run npm test before a push."), "{text}");
    assert!(text.find("before a push") < text.find("Would you like to proceed?"));
    assert!(text.contains("❯ 1. Yes, bypass"), "{text}");
    assert!(text.contains("3. Tell what to change"), "{text}");
    assert!(!text.contains("of 3"), "{text}");
}

#[test]
fn a_long_plan_scrolls_with_the_wheel_and_pages_while_the_choices_stay() {
    let plan: String = (1..=50).map(|n| format!("step {n}\n")).collect();
    let mut dialog = review(&plan);
    let first = drawn(&dialog, 24);
    assert_eq!(first.len(), 24);
    assert!(first.iter().any(|row| row.trim() == "step 1"));
    assert!(first.iter().any(|row| row.contains("1–12 of 50")));
    assert_eq!(dialog.answer(&Key::WheelDown(0, 0)), None);
    let moved = drawn(&dialog, 24);
    assert!(!moved.iter().any(|row| row.trim() == "step 1"));
    assert!(moved.iter().any(|row| row.trim() == "step 4"));
    assert!(moved.iter().any(|row| row.contains("❯ 1. Yes, bypass")));
    assert_eq!(dialog.selected, 0);
    dialog.answer(&Key::End);
    let end = drawn(&dialog, 24);
    assert!(end.iter().any(|row| row.trim() == "step 50"));
    dialog.answer(&Key::PageUp);
    assert!(!drawn(&dialog, 24).iter().any(|row| row.trim() == "step 50"));
}

#[test]
fn the_arrows_choose_and_the_last_choice_takes_what_to_change() {
    let mut dialog = review(PLAN);
    drawn(&dialog, 40);
    assert_eq!(dialog.answer(&Key::Down), None);
    assert_eq!(dialog.answer(&Key::Enter), Some(Some(1)));
    assert_eq!(dialog.answer(&Key::Text("3".into())), None);
    assert_eq!(dialog.answer(&Key::Enter), None);
    dialog.answer(&Key::Text("split step 2".into()));
    let lines = drawn(&dialog, 40);
    let (row, _) = dialog.cursor().unwrap();
    assert!(lines[row].contains("Tell what to change: split step 2"));
    assert_eq!(dialog.answer(&Key::Enter), Some(Some(2)));
    assert_eq!(dialog.picked(), vec!["split step 2".to_string()]);
    assert_eq!(dialog.answer(&Key::Escape), Some(None));
}

#[test]
fn each_document_has_its_own_tab_and_the_choices_approve_them_all() {
    let pages = [
        (
            "orders/AGENTS.md".to_string(),
            "# Orders\nRun mvn test.".to_string(),
        ),
        (
            "payments/AGENTS.md".to_string(),
            "# Payments\nRun go test.".to_string(),
        ),
    ];
    let mut dialog = Dialog::review(
        &Theme::new(Level::Plain),
        &pages,
        &["Yes, bypass", "Yes, manually"],
        "Tell what to change",
    );
    let first = drawn(&dialog, 30).join("\n");
    assert!(first.contains("1 orders/AGENTS.md") && first.contains("2 payments/AGENTS.md"));
    assert!(first.contains("Run mvn test.") && !first.contains("Run go test."));
    assert!(first.contains("tab or ←→ to switch files"), "{first}");
    assert_eq!(dialog.answer(&Key::Right), None);
    let second = drawn(&dialog, 30).join("\n");
    assert!(second.contains("Run go test.") && !second.contains("Run mvn test."));
    assert!(second.contains("Ready to go ahead?") && second.contains("❯ 1. Yes, bypass"));
    dialog.answer(&Key::Tab);
    assert!(drawn(&dialog, 30).join("\n").contains("Run go test."));
    dialog.answer(&Key::Text("3".into()));
    dialog.answer(&Key::Text("ab".into()));
    dialog.answer(&Key::Left);
    assert!(drawn(&dialog, 30).join("\n").contains("Run go test."));
    dialog.answer(&Key::BackTab);
    assert!(drawn(&dialog, 30).join("\n").contains("Run mvn test."));
    assert_eq!(dialog.answer(&Key::Enter), Some(Some(2)));
    assert_eq!(dialog.picked(), vec!["ab".to_string()]);
}
