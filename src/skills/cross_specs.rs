use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Find the open specs that touch the same things, and the ones the integration branch has overtaken. Change no code and no spec.

1. List the open specs: list the folder `{folder}/worktrees` of the repository at the root of the workspace, or of each repository when the root is no repository, and read `specs/changes/*.md` in every worktree found there. A search from the root skips that folder, so name it.
2. Read the Touches, Contract and Services sections of each spec.
3. Overlap: two specs that name the same module, contract, message or part of a living description. For each pair say what they share and propose which goes first, or which contract must be settled before both.
4. Overtaken: run a plain `git fetch` in each repository a spec lists, then, with bash and `folder` set to the task's worktree there, `git diff HEAD...origin/<integration branch> --stat`. When the integration branch changed something the spec touches, the spec is stale: say what changed and which sections must be read again.
5. Report three lists: the specs free to run in parallel, the pairs to run in sequence with the order, and the stale specs. A stale spec whose content must change goes back to the person who approved it.";

pub struct CrossSpecs;

impl Skill for CrossSpecs {
    fn name(&self) -> &'static str {
        "cross_specs"
    }

    fn description(&self) -> &'static str {
        "Find the open specs that touch the same things and the ones the integration branch has overtaken."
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
    fn changes_no_code_and_no_spec() {
        assert_eq!(CrossSpecs.name(), "cross_specs");
        assert!(
            CrossSpecs
                .instructions()
                .contains("Change no code and no spec")
        );
    }
}
