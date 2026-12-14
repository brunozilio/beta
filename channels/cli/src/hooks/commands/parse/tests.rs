use super::parse;
use crate::hooks::commands::model::{Action, Hook, When};

fn parsed(text: &str) -> Result<Vec<Hook>, String> {
    parse(Some(&json::parse(text).unwrap()))
}

#[test]
fn a_command_hook_and_an_agent_hook_are_read() {
    let hooks = parsed(
        r#"[{"on":"before_tool","tool":"Bash","command":"./check"},
                {"on":"stop","agent":"explore","prompt":"Were the tests run?"}]"#,
    )
    .unwrap();
    assert_eq!(hooks[0].action, Action::Command("./check".to_string()));
    assert!(hooks[0].matches(When::BeforeTool, Some("Bash")));
    let old = parse(Some(
        &json::parse(r#"[{"on":"after_tool","tool":"edit_file","command":"fmt"}]"#).unwrap(),
    ))
    .unwrap();
    assert!(old[0].matches(When::AfterTool, Some("Edit")));
    assert!(!hooks[0].matches(When::BeforeTool, Some("Read")));
    assert!(!hooks[0].matches(When::AfterTool, Some("Bash")));
    assert!(hooks[1].matches(When::Stop, None));
}

#[test]
fn a_hook_with_a_wrong_event_or_no_action_is_rejected_with_the_fix() {
    assert!(
        parsed(r#"[{"on":"sometimes","command":"x"}]"#)
            .unwrap_err()
            .contains("before_tool")
    );
    assert!(parsed(r#"[{"on":"stop"}]"#).is_err());
    assert!(parsed(r#"[{"on":"stop","command":"x","agent":"y"}]"#).is_err());
    assert!(parsed(r#"{"on":"stop"}"#).is_err());
    assert_eq!(parse(None), Ok(Vec::new()));
}
