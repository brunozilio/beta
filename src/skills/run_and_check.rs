use sdk::Skill;

const INSTRUCTIONS: &str = "After you change code, prove that it works before you say so. Passing tests are the author's evidence; you also run the change where a person or another program meets it.

1. Find how this project runs its checks and starts: the rules file (`AGENTS.md`), a Makefile, package.json scripts, Cargo.toml or the README.
2. Run the tests that cover your change with bash. Read the whole output: a passing summary line is not enough if there are warnings or skipped tests.
3. Then drive the change itself, the smallest path that makes the changed code run: a command line with the new flag, a request to the changed route, the screen that shows it. A server or another command that keeps running goes to the background (Bash with run_in_background: true): read TaskOutput until it says it is ready, check it, then stop it with TaskStop. For a web screen, when the browser tools are offered, load the browser-tools skill and use the screen the way a person would.
4. Try at least one thing around the change that a person could get wrong: an empty or repeated value, a missing field, the error next to the one you changed, doing it twice.
5. Do not drive live a path that deletes, publishes or sends outside the workspace when there is no safe target: say which path you did not run and why.
6. If something fails, fix the cause and run again. Do not weaken or delete a test to make it pass.
7. Report the verdict, PASS, FAIL, BLOCKED (you could not reach the change, and exactly where it stopped) or SKIP (no part of the change runs: docs or tests only), then each thing you did with what it printed, and what surprised you. Partly working is FAIL. When the output is ambiguous, FAIL with the output attached. If you could not run anything, say that plainly instead of saying it works.";

pub struct RunAndCheck;

impl Skill for RunAndCheck {
    fn name(&self) -> &'static str {
        "run-and-check"
    }

    fn description(&self) -> &'static str {
        "After changing code, run it or its tests and read the output before saying it works."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_model_to_run_and_read_the_output() {
        assert_eq!(RunAndCheck.name(), "run-and-check");
        assert!(RunAndCheck.instructions().contains("Read the whole output"));
    }

    #[test]
    fn drives_the_change_itself_probes_around_it_and_ends_with_a_verdict() {
        let said = RunAndCheck.instructions();
        assert!(said.contains("drive the change itself"));
        assert!(said.contains("at least one thing around the change"));
        assert!(
            ["PASS", "FAIL", "BLOCKED", "SKIP"]
                .iter()
                .all(|v| said.contains(v))
        );
    }
}
