use super::{Named, asking, line_of, read, title_of};

#[test]
fn the_title_is_read_from_the_json_and_kept_to_one_short_line() {
    assert_eq!(
        title_of("Sure: {\"title\": \"Kiro sign-in\"}").as_deref(),
        Some("Kiro sign-in")
    );
    assert_eq!(title_of("{\"title\": \"  \"}"), None);
    assert_eq!(title_of("no json"), None);
    let long = format!("{{\"title\": \"{}\\nmore\"}}", "a".repeat(80));
    assert_eq!(title_of(&long).map(|t| t.len()), Some(60));
}

#[test]
fn a_line_for_a_task_is_whole_so_whoever_keeps_it_cuts_it_at_a_word() {
    let long = format!("{{\"title\": \"{}\\nmore\"}}", "a ".repeat(80));
    assert_eq!(line_of(&long).map(|line| line.len()), Some(159));
}

#[test]
fn one_answer_holds_the_title_and_the_priority_of_a_task() {
    let named = |title: &str, priority: &str| {
        Some(Named {
            title: title.to_string(),
            priority: priority.to_string(),
        })
    };
    let both = r#"{"title": "Cart", "priority": "high\nmore"}"#;
    assert_eq!(read(both), named("Cart", "high"));
    assert_eq!(read(r#"{"priority": "low"}"#), named("", "low"));
    assert_eq!(
        read(r#"{"title": "Cart", "priority": 3}"#),
        named("Cart", "")
    );
    assert_eq!(read("none"), None);
}

#[test]
fn a_task_is_asked_for_both_and_never_for_a_title_alone() {
    let asked = asking("Portuguese");
    assert!(!asked.contains("single \"title\" field"));
    assert!(asked.contains("write the title in Portuguese"));
    assert!(asked.ends_with("one of those five words in English."));
}
