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
fn the_prototype_is_written_while_planning() {
    let own = "/work/.agents/prototype/shop/src/App.jsx";
    assert_eq!(decided(own), Decision::Allow);
    for other in [
        "/work/.agents/prototype",
        "/work/.agents/prototypes/a",
        "/work/.agents/prototype/../settings.json",
        "/work/shop/.agents/prototype/a",
    ] {
        assert!(matches!(decided(other), Decision::Deny(_)), "{other}");
    }
}

#[test]
fn tells_the_model_it_is_in_plan_mode() {
    assert!(Plan.instructions().contains("plan mode"));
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
fn plan_mode_works_without_any_agent_or_skill_and_names_none() {
    let text = Plan.instructions();
    for name in ["plan agent", "implementer", "task skill", "task flow"] {
        assert!(!text.contains(name), "{name}");
    }
    assert!(text.contains("when an agent offered to you designs plans"));
    assert!(text.contains("When a skill offered to you covers the request"));
}
