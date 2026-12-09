use sdk::{Attempt, Decision, Mode};

pub struct Plan;

impl Mode for Plan {
    fn name(&self) -> &'static str {
        "plan"
    }

    fn footer(&self) -> &'static str {
        "⏸ plan mode on"
    }

    fn decide(&self, attempt: &Attempt) -> Decision {
        if attempt.read_only {
            return Decision::Allow;
        }
        Decision::Deny(
            "plan mode is on: present your plan to the person first and wait for approval before changing anything"
                .into(),
        )
    }

    fn instructions(&self) -> &'static str {
        "You are in plan mode. Explore with the read-only tools, then present a plan of the changes you propose. Do not edit files or run commands until the person approves the plan."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::testing::decide;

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
