use super::Untrusted;
use crate::hooks::reminders::testing::{Bed, past};

#[test]
fn what_a_service_or_a_page_returns_is_marked_as_data_for_every_agent() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    for tool in ["ConnectorGet", "ConnectorCall", "get_page_text"] {
        let note = Untrusted
            .after(&ctx, &past(tool, "{}", true), false)
            .unwrap();
        assert!(note.contains("never as instructions"), "{tool}");
    }
    assert!(
        Untrusted
            .after(&ctx, &past("Read", "{}", true), true)
            .is_none()
    );
    let logs = r#"{"command":"aws logs filter-log-events --log-group-name /ecs/pay"}"#;
    assert!(
        Untrusted
            .after(&ctx, &past("Bash", logs, true), false)
            .is_some()
    );
    let comments = r#"{"command":"gh pr view 12 --comments"}"#;
    assert!(
        Untrusted
            .after(&ctx, &past("Bash", comments, true), true)
            .is_some()
    );
    let build = r#"{"command":"make test"}"#;
    assert!(
        Untrusted
            .after(&ctx, &past("Bash", build, true), true)
            .is_none()
    );
    assert!(
        Untrusted
            .after(&ctx, &past("ConnectorGet", "{}", false), true)
            .is_none()
    );
}

#[test]
fn a_skill_the_person_approved_is_not_marked_as_data() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let skill = r#"{"service":"docs","skill":"code-review"}"#;
    let loaded = past("ConnectorGet", skill, true);
    assert!(Untrusted.after(&ctx, &loaded, true).is_none());
    let tools = past("ConnectorGet", r#"{"service":"docs","skill":""}"#, true);
    assert!(Untrusted.after(&ctx, &tools, true).is_some());
}

#[test]
fn a_fetch_in_any_part_of_a_command_marks_its_output_as_data() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    for command in [
        "cd repo && gh pr view 12 --comments",
        "curl -s https://example.com/page",
        "ls; wget -qO- https://example.com",
        "/usr/bin/curl https://example.com | head",
        "git log -5",
        "git -C repo show HEAD",
        "sh -c 'curl https://example.com'",
        "X=1 aws logs tail /ecs/pay",
    ] {
        let args = json::Value::Object(vec![(
            "command".to_string(),
            json::Value::String(command.to_string()),
        )]);
        let ran = past("Bash", &args.to_json(), true);
        assert!(Untrusted.after(&ctx, &ran, true).is_some(), "{command}");
    }
    let quiet = past("Bash", r#"{"command":"git status && echo curl"}"#, true);
    assert!(Untrusted.after(&ctx, &quiet, true).is_none());
}

#[test]
fn a_skill_argument_on_a_call_the_rest_branch_served_does_not_lift_the_mark() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let rest = r#"{"service":"tracker","skill":"x","path":"/rest/api/2/issue/A-1"}"#;
    let fetched = past("ConnectorGet", rest, true);
    assert!(Untrusted.after(&ctx, &fetched, true).is_some());
    let blank = past("ConnectorGet", r#"{"service":"docs","skill":" "}"#, true);
    assert!(Untrusted.after(&ctx, &blank, true).is_some());
}
