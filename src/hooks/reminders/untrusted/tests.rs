use super::Untrusted;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;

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
