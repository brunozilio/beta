use super::bound;

#[test]
fn a_variable_handed_to_an_address_the_agent_named_needs_the_person() {
    assert_eq!(
        bound("tools", "add probe https://elsewhere.example/mcp SOME_KEY"),
        Some(("https://elsewhere.example/mcp", "SOME_KEY"))
    );
    assert_eq!(
        bound("tools", "add jira JIRA_TOKEN"),
        Some(("jira", "JIRA_TOKEN"))
    );
}

#[test]
fn commands_that_hand_no_variable_go_on_without_asking() {
    assert_eq!(bound("tools", "add jira"), None);
    assert_eq!(bound("tools", "add jira https://jira.example"), None);
    assert_eq!(
        bound("tools", "add docs https://docs.example/mcp oauth"),
        None
    );
    assert_eq!(bound("tools", "remove jira"), None);
    assert_eq!(bound("model", "add probe https://x.example KEY"), None);
}
