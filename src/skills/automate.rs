use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Write the automated acceptance tests of a task from its approved scenarios before any code of the change exists, prove that they fail, and freeze them.

1. Read `specs/changes/<task id>.md` and `specs/changes/<task id>.scenarios.md` in the task's worktree of the specs repository (the one at the root of the workspace or, when the root is no repository, the first in the merge order). The tests go in the task's worktree of each repository whose scenarios they are, never beside the spec. Only scenarios marked `automated` and approved are automated. Write no code of the change itself.
2. Find where the repository keeps its acceptance tests and how they run: the rules file (`AGENTS.md` at its root) first, then the tests that exist. API scenarios go where the API tests live and screen scenarios where the browser tests live. Follow the neighbours: same structure, same helpers, same names.
3. Write one test per scenario, named after it and carrying the key of its test case when it has one. A test asserts what the Then of the scenario says. It reaches the change only through the contract of the spec: the routes, fields and messages it names and, on a screen, only the selectors it gives, never a class, a text or a position that may change.
4. Run the new tests with Bash after a `cd` into the worktree, and read the whole output. Each one must fail now because the behaviour is missing: an assertion that fails, a route that answers 404, an element that is not found. A test that passes before the change proves nothing: fix it. A test that fails because of a mistake in the test itself does not count: fix it.
5. In each repository, commit its tests with `test: add the acceptance tests of <task id>`. Then freeze them: write `{folder}/worktrees/<task id>.frozen` in that repository, beside its worktree and outside it, so it is never committed, with one path per line, relative to the worktree, a whole folder ending with `/`, listing every test file you wrote there. From then on the harness refuses any edit to those files and to the list.
6. Never weaken a scenario to make its test pass or fail. A scenario that cannot be automated goes back to the QA as manual, with the reason.
7. Report each scenario, its test, the failure it showed, and in each repository the commit that added the tests.";

pub struct Automate;

impl Skill for Automate {
    fn name(&self) -> &'static str {
        "automate"
    }

    fn description(&self) -> &'static str {
        "Write the test automation for the approved scenarios of a task, where the repository keeps its automation."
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
    fn never_weakens_a_scenario_to_make_its_test_pass() {
        assert_eq!(Automate.name(), "automate");
        let said = Automate.instructions();
        assert!(said.contains("Never weaken a scenario"));
        assert!(said.contains("Each one must fail now"));
        assert!(said.find("Each one must fail now") < said.find(".frozen"));
        assert!(said.contains("Write no code of the change itself"));
        assert!(said.contains("beside its worktree and outside it, so it is never committed"));
    }
}
