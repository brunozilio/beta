use sdk::Skill;

const INSTRUCTIONS: &str = "Write the test automation for the approved scenarios of a task, in the task's worktree.

1. Read `specs/changes/<task id>.scenarios.md`. Only scenarios marked `automated` and approved by the QA are automated.
2. Find where this repository keeps its automation and how it runs: the rules file (`AGENTS.md` at the root of the repository) first, then the tests that exist. API scenarios go where the API tests live and screen scenarios where the browser tests live. Follow the neighbours: same structure, same helpers, same names.
3. Write one test per scenario, named after it and carrying the key of its test case when it has one. A test asserts what the Then of the scenario says, not what the code happens to do.
4. Run the new tests with bash, `folder` set to the worktree, and read the whole output. A test that passes without the change in place proves nothing: say so.
5. Never weaken a scenario to make its test pass. A scenario that cannot be automated goes back to the QA as manual, with the reason.
6. Commit in small Conventional Commits and report each scenario, its test and what you saw when it ran.";

pub struct Automate;

impl Skill for Automate {
    fn name(&self) -> &'static str {
        "automate"
    }

    fn description(&self) -> &'static str {
        "Write the test automation for the approved scenarios of a task, where the repository keeps its automation."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_weakens_a_scenario_to_make_its_test_pass() {
        assert_eq!(Automate.name(), "automate");
        assert!(Automate.instructions().contains("Never weaken a scenario"));
    }
}
