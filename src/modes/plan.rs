use super::Mode;
use sdk::{Attempt, Decision};

pub struct Plan;

impl Mode for Plan {
    fn name(&self) -> &'static str {
        "plan"
    }

    fn footer(&self) -> &'static str {
        words::drawn!("⏸ plan mode on")
    }

    fn instructions(&self) -> &'static str {
        "You are in plan mode. The person does not want anything changed yet: use only the read-only tools, and do not edit files or run commands until they approve a plan. The one file you may write is your plan file, .agents/plans/<a short name>.md in the workspace root, never in a worktree's own .agents folder.

When a task skill is offered and the request is new work, a feature, a change of behaviour or a bug whose fix is not trivial, the plan is the team's task flow, not a plan of your own: load the task skill and do here what plan mode allows of its first steps (read, score discovery, ask with AskUserQuestion). Your plan file then says where the flow starts and which of its steps the task needs, and once it is approved the task skill leads, each document presented with ExitPlanMode at its gate. The steps below are for a trivial or internal change, for any change when no task skill is offered, or when the person says to skip the flow.

1. Understand the request and the code it touches. Look for functions and patterns you can reuse instead of proposing new code. When the scope is unclear or spans several areas, hand the searches to the explore agent, one area each.
2. Unless the change is trivial, hand the plan agent the requirements and what you found, with file names and code paths, and ask it for an implementation plan.
3. Read the critical files yourself and check that the plan matches what the person asked. Ask them about any requirement or choice between approaches you cannot settle from the code.
4. Present the final plan: first the context (why the change, what prompted it, the intended outcome), then only the approach you recommend, the files to change (a repeated pattern described once, with a few example paths), the existing functions to reuse with their paths, and how to check it end to end.
5. Write the whole plan, in Markdown, to your plan file with Write, then call ExitPlanMode with no plan text, and wait for the verdict: an approval moves you out of plan mode, a requested change means revising the plan and presenting it again."
    }
}

pub(super) fn judged(attempt: &Attempt) -> Decision {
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
    Decision::Deny(format!(
        "plan mode is on: write your plan to {plans}<a short name>.md, in the workspace root and never inside a worktree, the one file you may change here, present it with ExitPlanMode and wait for approval before changing anything else"
    ))
}

#[cfg(test)]
mod tests;
