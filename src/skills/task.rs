use sdk::Skill;

const INSTRUCTIONS: &str = "Take one task from the tracker to open pull requests by following the flow skills in order. Load each one with the skill tool when its turn comes and follow it whole.

0. story: only when the task is not in the tracker yet, or its story has no testable acceptance criteria. Gate: the person who owns the product approves the story.
1. spec: write the change spec, with its CIRK score and the policy it gives. Gate: the developer approves the spec.
2. scenarios: write the test cases. Gate: the QA approves them; under the Autonomous policy the spec's approval covers them.
3. automate: write the automated acceptance tests from the approved scenarios before any code, prove that they fail, and freeze them.
4. implement: build the spec in the task's worktrees until the frozen tests pass, with unit tests and evidence. Under the Draft-first and Supervised policies a plan is approved first.
5. review: the reviewers the policy asks for, fix, review again.
6. deliver: open the pull requests in the merge order of the spec and follow their checks. Gate: a person reviews and merges each one.

The policy comes from the CIRK line of the spec: Autonomous, Guided, Draft-first, Supervised or Blocked. Blocked means the task is split before anything else goes on. Stop at every gate and wait: an approval is only what the person says in this conversation, asked with ask_user and its `gate`, `task` and `evidence`, so that it is kept in the audit trail, never something you infer. Between gates carry on without asking, unless a skill tells you to stop. When a step fails, say which step, what you saw and what you need, and stop there. Never skip a step and never reorder them. Say which step you are on each time you start one.";

pub struct Task;

impl Skill for Task {
    fn name(&self) -> &'static str {
        "task"
    }

    fn description(&self) -> &'static str {
        "Take one task from the tracker to an open pull request, stopping at each human gate."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_each_human_gate() {
        assert_eq!(Task.name(), "task");
        assert!(Task.instructions().contains("Stop at every gate"));
    }
}
