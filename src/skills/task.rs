use sdk::Skill;

const INSTRUCTIONS: &str = "Take one task from the tracker to an open pull request by following the flow skills in order. Load each one with the skill tool when its turn comes and follow it whole.

0. story: only when the task is not in the tracker yet, or its story has no testable acceptance criteria. Gate: the person who owns the product approves the story.
1. spec: write the change spec. Gate: the person approves the spec.
2. scenarios: write the test cases. Gate: the QA approves them.
3. implement: build the spec in the task's worktree, with tests and evidence.
4. automate: write the automation for the approved scenarios.
5. review: three independent reviewers, fix, review again.
6. deliver: open the pull request and follow its checks. Gate: a person reviews and merges.

Stop at every gate and wait: an approval is only what the person says in this conversation, never something you infer. Between gates carry on without asking, unless a skill tells you to stop. When a step fails, say which step, what you saw and what you need, and stop there. Never skip a step and never reorder them. Say which step you are on each time you start one.";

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
