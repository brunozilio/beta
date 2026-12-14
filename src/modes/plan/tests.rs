use super::*;
use crate::modes::testing::decide;

#[test]
fn reads_are_allowed_and_changes_are_denied_with_a_reason() {
    assert_eq!(decide(judged, true, false), Decision::Allow);
    for edits in [true, false] {
        let Decision::Deny(reason) = decide(judged, false, edits) else {
            panic!("expected a denial");
        };
        assert!(reason.contains("write your plan to /work/.agents/plans/<a short name>.md"));
    }
}

fn decided(path: &str) -> Decision {
    let (args, files) = (json::Value::Null, testkit::Memory::default());
    let paths = [path.to_string()];
    judged(&sdk::Attempt {
        tool: "Write",
        args: &args,
        read_only: false,
        edits: true,
        paths: &paths,
        root: "/work",
        files: &files,
        skill: None,
    })
}

#[test]
fn the_plan_file_is_the_one_edit_plan_mode_allows() {
    assert_eq!(decided("/work/.agents/plans/route.md"), Decision::Allow);
    assert!(matches!(decided("/work/src/main.rs"), Decision::Deny(_)));
}

#[test]
fn tells_the_model_it_is_in_plan_mode() {
    assert!(Plan.instructions().contains("plan mode"));
    assert_eq!(Plan.footer(), "⏸ plan mode on");
}

#[test]
fn a_refused_plan_inside_a_worktree_names_the_folder_of_the_workspace_root() {
    let Decision::Deny(reason) = decided("/work/.agents/worktrees/task/.agents/plans/route.md")
    else {
        panic!("expected a denial");
    };
    assert!(
        reason.contains("/work/.agents/plans/<a short name>.md"),
        "{reason}"
    );
    assert!(reason.contains("never inside a worktree"), "{reason}");
}

#[test]
fn new_work_in_plan_mode_is_planned_as_the_task_flow_when_one_is_offered() {
    let text = Plan.instructions();
    assert!(text.contains("When a task skill is offered and the request is new work"));
    assert!(text.contains("the plan is the team's task flow"));
    assert!(text.contains("load the task skill"));
    assert!(text.contains("presented with ExitPlanMode at its gate"));
    assert!(text.contains("for any change when no task skill is offered"));
    assert!(text.contains("or when the person says to skip the flow"));
}
