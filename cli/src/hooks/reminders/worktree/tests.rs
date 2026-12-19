use super::{Worktree, named};
use crate::hooks::reminders::testing::{Bed, Still, fired_in, past};
use sdk::hook::Event;
use sdk::{Block, Message, Role};

#[test]
fn the_rule_is_in_the_system_prompt_while_the_guardrail_holds_a_checkout() {
    let bed = Bed::default();
    let reminder = Worktree::new(vec!["/work/api".to_string(), "/work/web".to_string()]);
    let rule = reminder.system(&bed.ctx(), false).unwrap();
    assert!(rule.contains("(/work/api, /work/web) is never changed"));
    assert!(rule.contains(&toolbox::brand::fill(
        "git worktree add {folder}/worktrees/<task id> -b <task id>"
    )));
    assert!(rule.contains("`cd` into it before every other command"));
    assert!(rule.contains(&toolbox::brand::fill(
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

fn task_of(still: &Still) -> Option<String> {
    let metadata = still.metadata.lock().unwrap();
    let kept = metadata
        .get("task")
        .and_then(json::Value::as_str)
        .map(str::to_string);
    assert_eq!(kept, *still.task.lock().unwrap());
    kept
}

#[test]
fn the_task_is_the_worktree_a_command_or_an_edit_works_in() {
    let bed = Bed::default();
    let hooks = Worktree::new(Vec::new()).reminded().hooks;
    let still = Still::default();
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("go".to_string())],
    };
    let prompt = Event::UserPromptSubmit {
        text: "go",
        message: &message,
        room: sdk::hook::Room::default(),
    };
    fired_in(&hooks, &bed.ctx(), &prompt, (true, &still));
    assert_eq!(task_of(&still), None);
    let after = |args: &str, ok: bool, main: bool| {
        let done = past(
            if args.contains("command") {
                "Bash"
            } else {
                "Edit"
            },
            args,
            ok,
        );
        let event = Event::PostToolUse {
            past: &done,
            text: "",
        };
        fired_in(&hooks, &bed.ctx(), &event, (main, &still));
    };
    after(
        &toolbox::brand::fill(
            r#"{"command":"git worktree add {folder}/worktrees/ABC-1 -b ABC-1 origin/develop","folder":"/work/api"}"#,
        ),
        true,
        true,
    );
    assert_eq!(task_of(&still).as_deref(), Some("ABC-1"));
    after(
        &toolbox::brand::fill(r#"{"command":"cat {folder}/worktrees/README.md"}"#),
        true,
        true,
    );
    assert_eq!(task_of(&still).as_deref(), Some("ABC-1"));
    let failed =
        &toolbox::brand::fill(r#"{"path":"/work/api/{folder}/worktrees/ABC-7/src/main.rs"}"#);
    after(failed, false, false);
    assert_eq!(task_of(&still).as_deref(), Some("ABC-1"));
    let edited =
        &toolbox::brand::fill(r#"{"path":"/work/api/{folder}/worktrees/ABC-2/src/main.rs"}"#);
    after(edited, true, false);
    assert_eq!(task_of(&still).as_deref(), Some("ABC-2"));
    let start = Event::SessionStart { resumed: false };
    fired_in(&hooks, &bed.ctx(), &start, (true, &still));
    assert_eq!(task_of(&still), None);
}

#[test]
fn a_worktree_folder_a_file_kept_beside_it_or_a_bare_folder_name_their_task_or_none() {
    assert_eq!(
        named(&toolbox::brand::fill("/repo/{folder}/worktrees/PAY-12/")).as_deref(),
        Some("PAY-12")
    );
    assert_eq!(
        named(&toolbox::brand::fill(
            "cat /repo/{folder}/worktrees/PAY-12.notes"
        ))
        .as_deref(),
        Some("PAY-12")
    );
    assert_eq!(
        named(&toolbox::brand::fill("ls /repo/{folder}/worktrees/")),
        None
    );
    assert_eq!(
        named(&toolbox::brand::fill("ls /repo/{folder}/worktrees")),
        None
    );
    assert_eq!(
        named(&toolbox::brand::fill(
            "cd {folder}/worktrees/A-1 && cp x {folder}/worktrees/B-2/y"
        ))
        .as_deref(),
        Some("B-2")
    );
}
