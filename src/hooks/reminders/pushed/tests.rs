use super::Pushed;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;

fn bash(command: &str) -> String {
    format!(r#"{{"command":"{command}"}}"#)
}

#[test]
fn a_push_asks_once_per_message_to_follow_the_ci_it_started() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let pushed = Pushed::default();
    let push = past("Bash", &bash("git push origin HEAD:main"), true);
    let note = pushed.output(&ctx, &push, "", true).unwrap();
    assert!(note.contains("gh run list --commit") && note.contains("say so plainly"));
    assert_eq!(pushed.output(&ctx, &push, "", true), None);
    pushed.message(&ctx, false);
    assert!(pushed.output(&ctx, &push, "", true).is_some());
}

#[test]
fn a_script_that_prints_what_git_pushed_counts_as_a_push() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let deliver = past("Bash", &bash("make deliver"), true);
    let printed = "ok\nTo github.com:team/app.git\n   1a2b3c4..5d6e7f8  main -> main\n * [new tag]         v1.2.3 -> v1.2.3\ndelivered v1.2.3";
    assert!(
        Pushed::default()
            .output(&ctx, &deliver, printed, true)
            .is_some()
    );
}

#[test]
fn other_commands_failed_pushes_and_subagents_are_left_alone() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let pushed = Pushed::default();
    let push = bash("git push");
    assert_eq!(
        pushed.output(&ctx, &past("Bash", &push, false), "", true),
        None
    );
    assert_eq!(
        pushed.output(&ctx, &past("Bash", &push, true), "", false),
        None
    );
    let log = past("Bash", &bash("git log -1"), true);
    assert_eq!(pushed.output(&ctx, &log, "To do: a -> b", true), None);
    assert_eq!(
        pushed.output(&ctx, &past("Read", &push, true), "", true),
        None
    );
}
