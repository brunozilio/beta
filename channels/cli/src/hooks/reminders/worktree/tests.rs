use super::{Worktree, named};
use crate::hooks::reminders::testing::{Bed, past};

#[test]
fn the_rule_is_in_the_system_prompt_while_the_guardrail_holds_a_checkout() {
    let bed = Bed::default();
    let reminder = Worktree::new(vec!["/work/api".to_string(), "/work/web".to_string()]);
    let rule = reminder.system(&bed.ctx(), false).unwrap();
    assert!(rule.contains("(/work/api, /work/web) is never changed"));
    assert!(rule.contains(&sys::brand::fill(
        "git worktree add {folder}/worktrees/<task id> -b <task id>"
    )));
    assert!(rule.contains("`cd` into it before every other command"));
    assert!(rule.contains(&sys::brand::fill(
        "worktree_exceptions in its {folder}/settings.json"
    )));
    assert!(!rule.contains('{'));
    reminder
        .settings
        .set(&json::parse(r#"{"worktree_guardrail":false}"#).unwrap());
    assert_eq!(reminder.system(&bed.ctx(), true), None);
    reminder.settings.set(&json::Value::Null);
    assert!(reminder.system(&bed.ctx(), true).is_some());
    assert_eq!(Worktree::new(Vec::new()).system(&bed.ctx(), true), None);
}

#[test]
fn the_task_is_the_worktree_a_command_or_an_edit_works_in() {
    let bed = Bed::default();
    let reminder = Worktree::new(Vec::new());
    reminder.message(&bed.ctx(), true);
    assert_eq!(reminder.task.get(), None);
    let created = &sys::brand::fill(
        r#"{"command":"git worktree add {folder}/worktrees/ABC-1 -b ABC-1 origin/develop","folder":"/work/api"}"#,
    );
    reminder.after(&bed.ctx(), &past("Bash", created, true), true);
    assert_eq!(reminder.task.get().as_deref(), Some("ABC-1"));
    let readme = &sys::brand::fill(r#"{"command":"cat {folder}/worktrees/README.md"}"#);
    reminder.after(&bed.ctx(), &past("Bash", readme, true), true);
    assert_eq!(reminder.task.get().as_deref(), Some("ABC-1"));
    let read =
        &sys::brand::fill(r#"{"path":"/work/{folder}/worktrees/ABC-9/specs/changes/ABC-9.md"}"#);
    reminder.after(&bed.ctx(), &past("Read", read, true), false);
    let failed = &sys::brand::fill(r#"{"path":"/work/api/{folder}/worktrees/ABC-7/src/main.rs"}"#);
    reminder.after(&bed.ctx(), &past("Edit", failed, false), false);
    assert_eq!(reminder.task.get().as_deref(), Some("ABC-1"));
    let edited = &sys::brand::fill(r#"{"path":"/work/api/{folder}/worktrees/ABC-2/src/main.rs"}"#);
    reminder.after(&bed.ctx(), &past("Edit", edited, true), false);
    assert_eq!(reminder.task.get().as_deref(), Some("ABC-2"));
    reminder.begin();
    assert_eq!(reminder.task.get(), None);
}

#[test]
fn a_worktree_folder_a_frozen_list_or_a_bare_folder_name_their_task_or_none() {
    assert_eq!(
        named(&sys::brand::fill("/repo/{folder}/worktrees/PAY-12/")).as_deref(),
        Some("PAY-12")
    );
    assert_eq!(
        named(&sys::brand::fill(
            "cat /repo/{folder}/worktrees/PAY-12.frozen"
        ))
        .as_deref(),
        Some("PAY-12")
    );
    assert_eq!(
        named(&sys::brand::fill("ls /repo/{folder}/worktrees/")),
        None
    );
    assert_eq!(
        named(&sys::brand::fill("ls /repo/{folder}/worktrees")),
        None
    );
    assert_eq!(
        named(&sys::brand::fill(
            "cd {folder}/worktrees/A-1 && cp x {folder}/worktrees/B-2/y"
        ))
        .as_deref(),
        Some("B-2")
    );
}
