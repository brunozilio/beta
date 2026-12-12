use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Implement an approved change spec. The spec is the contract and the frozen acceptance tests are its proof: build what they say, nothing more and nothing less.

1. Read `specs/changes/<task id>.md` whole in the task's worktree of the specs repository (the one at the root of the workspace or, when the root is no repository, the first in the merge order). The code changes in the task's worktree, `{folder}/worktrees/<task id>`, of each repository the spec lists. If the spec does not end with `Ready for an agent: yes`, or the person has not approved it, or the scenarios are not approved, or the acceptance tests are not frozen (`{folder}/worktrees/<task id>.frozen` in each repository with automated scenarios), stop and say so.
2. Work only inside the worktrees, each on its branch, named exactly after the task id. Run every command with Bash after a `cd` into the worktree. The main checkouts are never edited and you never commit on the integration branch.
3. Under the Draft-first and Supervised policies, first write `specs/changes/<task id>.plan.md` beside the spec, in the specs repository: the files to change in each repository, the order, the risks and how to undo each step. Present it whole with ExitPlanMode and change what the person asks until they approve it. No edit before it. Under Supervised, also show the diff of each repository before moving on to the next one, and wait for the person.
4. Follow the patterns already in the code. Read a neighbour of every file you create.
5. Plan the steps first, yourself or with the plan agent. Hand each mechanical, well-specified step to the implementer agent with a brief: the worktree folder, the files, the exact change, the tests to run and when it is done. Do a small or ambiguous step yourself. Never take its report on trust: read its diff and run its tests again.
6. Make the frozen acceptance tests pass without touching them, and write unit tests for the logic you add. Every acceptance criterion needs a test that failed before the change. On a screen, use the selectors of the contract exactly.
7. A frozen test that contradicts the spec, or cannot pass without breaking another criterion, is not yours to change: stop and tell the person which criterion and which test, with what you saw. Never work around it, skip it or turn it off.
8. Load the mutation skill and follow it on the lines you changed: every mutant that survives there is killed by a unit test or written down as equivalent with its reason.
9. Load the run-and-check skill and follow it: run the project's checks and the change itself, and read the whole output. No criterion is done without the command you ran and what it printed.
10. When the change alters what a service does, update its living description `specs/<service>.md` in the specs repository, on the task branch.
11. If the spec turns out to be wrong or incomplete, stop and report it. Never bend the spec to fit the code. The same holds for its CIRK line: when the work shows a score was too low (another service or module, more rounds than expected, a rule a person must read, a riskier rollout), stop, propose the new line and the policy it gives with one sentence of reason per changed score, and once the person approves it, write it in the spec under the old one, commit it on the task branch of the specs repository and go on under the new policy, its plan and reviewers included. A score is never lowered mid-task.
12. Commit in small Conventional Commits, in each repository on its task branch. Do not push and do not open the pull request: review comes first.
13. Finish with a report: each acceptance criterion, the test that proves it and the evidence you saw.";

pub struct Implement;

impl Skill for Implement {
    fn name(&self) -> &'static str {
        "implement"
    }

    fn description(&self) -> &'static str {
        "Implement an approved change spec on the task branch, with tests and evidence."
    }

    fn instructions(&self) -> &'static str {
        static TEXT: OnceLock<String> = OnceLock::new();
        sys::brand::filled(&TEXT, INSTRUCTIONS)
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
        assert!(text.contains("is not yours to change"));
        assert!(text.contains(".plan.md"));
        assert!(text.find("Load the mutation skill") < text.find("Load the run-and-check skill"));
    }

    #[test]
    fn raises_the_cirk_score_with_the_persons_approval_and_never_lowers_it() {
        let text = Implement.instructions();
        assert!(text.contains("propose the new line and the policy it gives"));
        assert!(text.contains("go on under the new policy"));
        assert!(text.contains("A score is never lowered mid-task"));
    }
}
