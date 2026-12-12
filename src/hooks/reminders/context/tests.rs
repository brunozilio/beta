use super::Context;
use crate::hooks::reminders::testing::Bed;
use sdk::Reminder;
use sdk::ports::Files;

fn context() -> Context {
    Context {
        os: "macos".to_string(),
        arch: "aarch64".to_string(),
    }
}

#[test]
fn only_the_first_message_carries_the_context() {
    let bed = Bed::default();
    assert!(context().message(&bed.ctx(), true).is_some());
    assert_eq!(context().message(&bed.ctx(), false), None);
}

#[test]
fn the_context_names_the_place_and_the_git_state_or_its_absence() {
    let bed = Bed::default();
    let said = |bed: &Bed| context().message(&bed.ctx(), true).unwrap();
    assert!(said(&bed).contains("not a git checkout"));
    assert!(bed.disk.commands().is_empty());
    bed.disk
        .write("/work/.git", "gitdir: /repo/.git/worktrees/work")
        .unwrap();
    bed.disk.output(0, "## main\n M src/a.rs\n");
    bed.disk.output(0, "abc123 feat: one\n");
    let text = said(&bed);
    assert!(text.contains("Today is ") && text.contains("/work on macos (aarch64)"));
    assert!(text.contains("## main") && text.contains("abc123 feat: one"));
    bed.disk.output(128, "fatal: not a git repository");
    bed.disk.output(128, "fatal: not a git repository");
    assert!(said(&bed).contains("not a git checkout"));
}
