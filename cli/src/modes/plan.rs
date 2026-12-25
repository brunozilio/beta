use super::Mode;
use sdk::{Attempt, Decision};
use std::path::{Component, Path};

pub struct Plan;

impl Mode for Plan {
    fn name(&self) -> &'static str {
        "plan"
    }

    fn instructions(&self) -> &'static str {
        "You are in plan mode. The person does not want anything changed yet: use only the read-only tools, and do not edit files or run commands until they approve a plan. The one file you may write is your plan file, .agents/plans/<a short name>.md in the workspace root, never in a worktree's own .agents folder; a prototype, when a tool offers one, is written only in .agents/prototype.

When a skill offered to you covers the request, load it and follow it as far as plan mode allows (reading and asking); your plan file then says how that skill goes on once the plan is approved.

1. Understand the request and the code it touches. Look for functions and patterns you can reuse instead of proposing new code. When the scope is unclear or spans several areas, hand the searches to the explore agent, one area each.
2. Unless the change is trivial, and when an agent offered to you designs plans, hand it the requirements and what you found, with file names and code paths, and ask it for an implementation plan.
3. Read the critical files yourself and check that the plan matches what the person asked. Ask them about any requirement or choice between approaches you cannot settle from the code.
4. Present the final plan: first the context (why the change, what prompted it, the intended outcome), then only the approach you recommend, the files to change (a repeated pattern described once, with a few example paths), the existing functions to reuse with their paths, and how to check it end to end.
5. Write the whole plan, in Markdown, to your plan file with Write, then call ExitPlanMode with no plan text, and wait for the verdict: an approval moves you out of plan mode, a requested change means revising the plan and presenting it again."
    }
}

fn inside(path: &Path, folder: &Path) -> bool {
    let up = |part| part == Component::ParentDir;
    path != folder && path.starts_with(folder) && !path.components().any(up)
}

pub(super) fn judged(attempt: &Attempt) -> Decision {
    if attempt.read_only {
        return Decision::Allow;
    }
    let plans = format!("{}/.agents/plans/", attempt.root.trim_end_matches('/'));
    let prototype = toolbox::tasks::prototype(Path::new(attempt.root));
    let written = |path: &String| path.starts_with(&plans) || inside(Path::new(path), &prototype);
    if attempt.edits && !attempt.paths.is_empty() && attempt.paths.iter().all(written) {
        return Decision::Allow;
    }
    Decision::Deny(format!(
        "plan mode is on: write your plan to {plans}<a short name>.md, in the workspace root and never inside a worktree, the one file you may change here, present it with ExitPlanMode and wait for approval before changing anything else"
    ))
}

#[cfg(test)]
mod tests;
