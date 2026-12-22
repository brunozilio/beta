use super::{line_of, title_of};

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
