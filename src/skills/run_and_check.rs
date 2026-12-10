use sdk::Skill;

const INSTRUCTIONS: &str = "After you change code, prove that it works before you say so.

1. Find how this project runs its checks: look for a Makefile, package.json scripts, Cargo.toml or a README section on testing.
2. Run the tests that cover your change, or run the program itself if there are none, with bash. A server or another command that keeps running goes to bash_background: read bash_output until it says it is ready, check it (curl, the tests), then stop it with bash_kill.
3. For a change to a web screen, when the browser tools are offered, load the browser_tools skill and look at the change in the browser as well.
4. Read the whole output. A passing summary line is not enough if there are warnings or skipped tests.
5. If something fails, fix the cause and run again. Do not weaken or delete a test to make it pass.
6. Report what you ran and what you saw. If you could not run anything, say that plainly instead of saying it works.";

pub struct RunAndCheck;

impl Skill for RunAndCheck {
    fn name(&self) -> &'static str {
        "run_and_check"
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
        assert_eq!(RunAndCheck.name(), "run_and_check");
        assert!(RunAndCheck.instructions().contains("Read the whole output"));
    }
}
