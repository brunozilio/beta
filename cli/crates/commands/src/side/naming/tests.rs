use super::title_of;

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
