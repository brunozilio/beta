use super::{seen, suggestion_of};

#[test]
fn a_suggestion_is_one_short_line_or_nothing() {
    assert_eq!(
        suggestion_of(" \"run the tests\"\n").as_deref(),
        Some("run the tests")
    );
    assert_eq!(suggestion_of(""), None);
    assert_eq!(suggestion_of("run the tests\nthen commit"), None);
    assert_eq!(suggestion_of(&"word ".repeat(13)), None);
}

#[test]
fn a_suggested_command_keeps_the_quotes_inside_it() {
    assert_eq!(
        suggestion_of("`!git commit -m \"fix\"`").as_deref(),
        Some("!git commit -m \"fix\"")
    );
    assert_eq!(
        suggestion_of("!echo 'done'").as_deref(),
        Some("!echo 'done'")
    );
}

#[test]
fn the_commands_just_ran_follow_the_conversation_each_cut_short() {
    let long = format!("<bash-input>make</bash-input>{}", "x\n".repeat(2_000));
    let shown = seen(
        "person: fix it".to_string(),
        &[long, "<bash-input>cargo test</bash-input>".to_string()],
    );
    assert!(shown.starts_with("person: fix it\n\nperson: <bash-input>make"));
    assert!(shown.ends_with("person: <bash-input>cargo test</bash-input>"));
    assert!(shown.chars().count() < 4_000);
}

#[test]
fn only_commands_are_enough_to_suggest_from() {
    assert_eq!(
        seen(String::new(), &["<bash-input>ls</bash-input>".to_string()]),
        "person: <bash-input>ls</bash-input>"
    );
}
