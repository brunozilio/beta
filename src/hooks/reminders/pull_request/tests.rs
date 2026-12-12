use super::PullRequest;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;

#[test]
fn an_opened_pull_request_is_followed_with_a_monitor_until_it_ends() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let create = r#"{"command":"git push -u origin fix && gh pr create --fill"}"#;
    let note = PullRequest
        .after(&ctx, &past("Bash", create, true), true)
        .unwrap();
    assert!(note.contains("start one monitor per pull request"));
    assert!(note.contains("gh event listen --resource <url> --follow"));
    assert!(note.contains("MERGED*|CLOSED*) exit"));
    assert!(note.contains("Never merge"));
}

#[test]
fn nothing_but_a_successful_create_by_the_main_agent_is_followed() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let create = r#"{"command":"gh pr create --fill"}"#;
    let view = r#"{"command":"gh pr view 12"}"#;
    assert!(
        PullRequest
            .after(&ctx, &past("Bash", create, false), true)
            .is_none()
    );
    assert!(
        PullRequest
            .after(&ctx, &past("Bash", create, true), false)
            .is_none()
    );
    assert!(
        PullRequest
            .after(&ctx, &past("Bash", view, true), true)
            .is_none()
    );
    assert!(
        PullRequest
            .after(&ctx, &past("Read", create, true), true)
            .is_none()
    );
}
