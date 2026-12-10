use sdk::Skill;

const INSTRUCTIONS: &str = "Implement an approved change spec. The spec is the contract: build what it says, nothing more and nothing less.

1. Go to the task's worktree, `.beta/worktrees/<task id>` in each repository the spec lists, and read `specs/changes/<task id>.md` there whole. If it does not end with `Ready for an agent: yes`, or the person has not approved it, or the QA has not approved `specs/changes/<task id>.scenarios.md`, stop and say so.
2. Work only inside the worktree, on its branch, which is named exactly after the task id. Run every command with bash and `folder` set to the worktree. The main checkout is never edited and you never commit on the integration branch.
3. Follow the patterns already in the code. Read a neighbour of every file you create.
4. Plan the steps first, yourself or with the plan agent. Hand each mechanical, well-specified step to the implementer agent with a brief: the worktree folder, the files, the exact change, the tests to run and when it is done. Do a small or ambiguous step yourself. Never take its report on trust: read its diff and run its tests again.
5. Write the tests with the code: unit tests for the logic and an integration test for each contract in the spec. Every acceptance criterion needs a test that fails without the change.
6. Load the run_and_check skill and follow it: run the project's checks and the change itself, and read the whole output. No criterion is done without the command you ran and what it printed.
7. When the change alters what a service does, update its living description `specs/<service>.md` on the same branch.
8. If the spec turns out to be wrong or incomplete, stop and report it. Never bend the spec to fit the code.
9. Commit in small Conventional Commits. Do not push and do not open the pull request: review comes first.
10. Finish with a report: each acceptance criterion, the test that proves it and the evidence you saw.";

pub struct Implement;

impl Skill for Implement {
    fn name(&self) -> &'static str {
        "implement"
    }

    fn description(&self) -> &'static str {
        "Implement an approved change spec on the task branch, with tests and evidence."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_evidence_for_every_criterion() {
        assert_eq!(Implement.name(), "implement");
        assert!(
            Implement
                .instructions()
                .contains("No criterion is done without the command you ran")
        );
    }

    #[test]
    fn hands_mechanical_steps_to_the_implementer_and_checks_its_work() {
        let text = Implement.instructions();
        assert!(text.contains("to the implementer agent with a brief"));
        assert!(text.contains("Never take its report on trust"));
    }
}
