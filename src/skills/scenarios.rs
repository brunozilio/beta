use sdk::Skill;

const INSTRUCTIONS: &str = "Turn the test scenarios of an approved spec into test cases the QA owns, before any code is written.

1. Read `specs/changes/<task id>.md` in the task's worktree. It must be approved and end with `Ready for an agent: yes`.
2. Write each scenario as a test case: a title, the acceptance criteria it proves, the preconditions, and the steps as Given, When, Then. Cover the failure paths, the limits of every field in the contract and who may and may not do it. A step on a screen names each element by the selector the contract gives it.
3. Mark each one `automated` or `manual`. Manual is only for what a person must judge. A scenario on an API is always automated.
4. Save them in `specs/changes/<task id>.scenarios.md` in the worktree of each repository whose tests they become.
5. Under the Autonomous policy of the spec, its approval covers the scenarios: go on without asking. Otherwise show them and ask the QA for approval with ask_user, passing `gate` scenarios, `task` and the scenario files as `evidence`. Change what they ask and ask again. No code is written before this approval.
6. After approval, register them in the test manager when connector_get lists one: follow what its description says, create one test case per scenario with connector_post, or connector_call when it is an MCP service, link each to the task, and write the key it returns next to the scenario in the file. With no test manager connected, say so and leave the file for the QA to register. Add a comment to the task in the tracker with the gate, who approved and when, from the audit trail.
7. Report the scenarios, which ones are manual and why, and the keys created.";

pub struct Scenarios;

impl Skill for Scenarios {
    fn name(&self) -> &'static str {
        "scenarios"
    }

    fn description(&self) -> &'static str {
        "Turn the scenarios of an approved spec into test cases, get the QA's approval and register them."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_the_qa_before_any_code_is_written() {
        assert_eq!(Scenarios.name(), "scenarios");
        assert!(
            Scenarios
                .instructions()
                .contains("No code is written before this approval")
        );
    }
}
