use super::{hooks, wanted};
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::hook::{Event, Update};

fn started(bed: &Bed, hooks: &[Box<dyn sdk::Hook>], args: &str) -> sdk::HookResult {
    let args = json::parse(args).unwrap();
    let event = Event::SubagentStart {
        agent: "builder",
        thread: "builder-1",
        prompt: "go",
        fork: false,
        args: &args,
        root: "/work",
        messages: &[],
    };
    fired(hooks, &bed.ctx(), &event, false)
}

fn stopped(bed: &Bed, hooks: &[Box<dyn sdk::Hook>], ok: bool) -> Option<Update> {
    let event = Event::SubagentStop {
        agent: "builder",
        thread: "builder-1",
        ok,
        stopped: false,
        kept: true,
        report: "built",
        messages: &[],
    };
    fired(hooks, &bed.ctx(), &event, false).update
}

#[test]
fn an_isolated_agent_works_in_its_own_worktree_which_goes_when_it_changes_nothing() {
    let (bed, hooks) = (Bed::default(), hooks());
    for said in ["abc123\n", "", "", "abc123\n", ""] {
        bed.disk.output(0, said);
    }
    let folder = toolbox::brand::fill("/work/{folder}/worktrees/builder-1");
    let answer = started(&bed, &hooks, r#"{"isolation":"worktree"}"#);
    assert_eq!(answer.update, Some(Update::Root(folder.clone())));
    let commands = bed.disk.commands();
    assert_eq!(
        commands[1],
        format!("git worktree add -b 'agent/builder-1' '{folder}' HEAD")
    );
    match stopped(&bed, &hooks, true) {
        Some(Update::Report(report)) => assert!(
            report.starts_with("built\n\n")
                && report.contains("changed nothing, so its worktree was removed"),
            "{report}"
        ),
        other => panic!("expected a report, found {other:?}"),
    }
    assert_eq!(stopped(&bed, &hooks, true), None);
}

#[test]
fn a_worktree_with_changes_is_kept_and_an_agent_without_isolation_is_left_alone() {
    let (bed, hooks) = (Bed::default(), hooks());
    assert!(started(&bed, &hooks, "{}").is_empty());
    assert!(!wanted(&json::parse("{}").unwrap()));
    for said in ["abc123\n", "", " M src/lib.rs\n", "abc123\n"] {
        bed.disk.output(0, said);
    }
    started(&bed, &hooks, r#"{"isolation":"worktree"}"#);
    match stopped(&bed, &hooks, true) {
        Some(Update::Report(report)) => {
            assert!(report.contains("kept for you to review"), "{report}")
        }
        other => panic!("expected a report, found {other:?}"),
    }
}

#[test]
fn a_workspace_without_git_refuses_the_isolated_agent_with_what_to_do() {
    let (bed, hooks) = (Bed::default(), hooks());
    bed.disk.output(128, "fatal: not a git repository\n");
    let refused = started(&bed, &hooks, r#"{"isolation":"worktree"}"#)
        .block
        .unwrap_or_default();
    assert!(
        refused.contains("run the agent without isolation"),
        "{refused}"
    );
}
