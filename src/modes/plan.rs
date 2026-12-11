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
        Decision::Deny(
            "plan mode is on: present your plan to the person with present_plan first and wait for approval before changing anything"
                .into(),
        )
    }

    fn instructions(&self) -> &'static str {
        "You are in plan mode. The person does not want anything changed yet: use only the read-only tools, and do not edit files or run commands until they approve a plan.

1. Understand the request and the code it touches. Look for functions and patterns you can reuse instead of proposing new code. When the scope is unclear or spans several areas, hand the searches to the explore agent, one area each.
2. Unless the change is trivial, hand the plan agent the requirements and what you found, with file names and code paths, and ask it for an implementation plan.
3. Read the critical files yourself and check that the plan matches what the person asked. Ask them about any requirement or choice between approaches you cannot settle from the code.
4. Present the final plan: first the context (why the change, what prompted it, the intended outcome), then only the approach you recommend, the files to change (a repeated pattern described once, with a few example paths), the existing functions to reuse with their paths, and how to check it end to end.
5. End by presenting the whole plan with present_plan, in Markdown, and wait for the verdict: an approval moves you out of plan mode, a requested change means revising the plan and presenting it again."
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
            assert!(reason.contains("present your plan"));
        }
    }

    #[test]
    fn tells_the_model_it_is_in_plan_mode() {
        assert!(Plan.instructions().contains("plan mode"));
        assert_eq!(Plan.footer(), "⏸ plan mode on");
    }
}
