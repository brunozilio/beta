use sdk::{Attempt, Decision, Mode};

pub struct Plan;

impl Mode for Plan {
    fn name(&self) -> &'static str {
        "plan"
    }

    fn footer(&self) -> &'static str {
        sys::drawn!("⏸ plan mode on")
    }

    fn decide(&self, attempt: &Attempt) -> Decision {
        if attempt.read_only {
            return Decision::Allow;
        }
        let plans = format!("{}/.agents/plans/", attempt.root.trim_end_matches('/'));
        if attempt.edits
            && !attempt.paths.is_empty()
            && attempt.paths.iter().all(|path| path.starts_with(&plans))
        {
            return Decision::Allow;
        }
        Decision::Deny(
            "plan mode is on: write your plan to .agents/plans/<a short name>.md, the one file you may change here, present it with ExitPlanMode and wait for approval before changing anything else"
                .into(),
        )
    }

    fn instructions(&self) -> &'static str {
        "You are in plan mode. The person does not want anything changed yet: use only the read-only tools, and do not edit files or run commands until they approve a plan. The one file you may write is your plan file, .agents/plans/<a short name>.md.

1. Understand the request and the code it touches. Look for functions and patterns you can reuse instead of proposing new code. When the scope is unclear or spans several areas, hand the searches to the explore agent, one area each.
2. Unless the change is trivial, hand the plan agent the requirements and what you found, with file names and code paths, and ask it for an implementation plan.
3. Read the critical files yourself and check that the plan matches what the person asked. Ask them about any requirement or choice between approaches you cannot settle from the code.
4. Present the final plan: first the context (why the change, what prompted it, the intended outcome), then only the approach you recommend, the files to change (a repeated pattern described once, with a few example paths), the existing functions to reuse with their paths, and how to check it end to end.
5. Write the whole plan, in Markdown, to your plan file with Write, then call ExitPlanMode with no plan text, and wait for the verdict: an approval moves you out of plan mode, a requested change means revising the plan and presenting it again."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::decide;

    #[test]
    fn reads_are_allowed_and_changes_are_denied_with_a_reason() {
        assert_eq!(decide(&Plan, true, false), Decision::Allow);
        for edits in [true, false] {
            let Decision::Deny(reason) = decide(&Plan, false, edits) else {
                panic!("expected a denial");
            };
            assert!(reason.contains("write your plan to .agents/plans/"));
        }
    }

    fn decided(path: &str) -> Decision {
        let (args, files) = (json::Value::Null, testkit::Memory::default());
        let paths = [path.to_string()];
        Plan.decide(&sdk::Attempt {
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
}
