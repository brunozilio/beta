use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Validate a release in the internal homologation environment and hand the evidence to the QA. You do not approve the release: the QA does.

1. Take the address of the environment from the repository's rules file (`AGENTS.md` at its root), or ask the person. Confirm with them that the release is deployed there.
2. For each task in the release, read its scenarios: from the test manager with connector_get when one is connected, otherwise from the pull request of the task.
3. Run the automated scenarios against the environment the way the rules file says, with bash and `folder` set to `{folder}`, and read the whole output.
4. For a scenario on a web screen that has no automation, when the browser tools are offered, load the browser_tools skill and do its steps in the browser. Say in the report that you did it by hand, with what the page, the console and the network showed.
5. For each scenario record passed, failed or not run, with the command and the lines of output that show it.
6. Register the results in the test manager with connector_post, or connector_call when it is an MCP service, when one is connected, following what its description says.
7. Report a failure with its task, its scenario, what was expected and what was seen. Do not fix it here: it goes back to the task.
8. Write the report to `{folder}/validations/<release>.md`: the results per task, the failures, and the manual scenarios still to be done, the riskiest first. When the tracker is connected, attach it to each task of the release with connector_attach.
9. Hand the QA the report. The verdict is the QA's, given in this conversation or in the test manager.";

pub struct Validate;

impl Skill for Validate {
    fn name(&self) -> &'static str {
        "validate"
    }

    fn description(&self) -> &'static str {
        "Run the automated scenarios of a release in the homologation environment and hand the evidence to the QA."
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
    fn leaves_the_approval_to_the_qa() {
        assert_eq!(Validate.name(), "validate");
        assert!(
            Validate
                .instructions()
                .contains("You do not approve the release")
        );
    }
}
