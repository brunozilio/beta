use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Turn a production incident into a bug the team fixes through the flow. You never fix, restart, roll back or run a runbook yourself: the person on call decides every remediation.

1. Get the incident: an alert, a link from the observability tool or a ticket in the tracker. Read it with ConnectorGet, or ConnectorCall for an MCP service. Note the service, the environment, the time of the first sign and who is affected; ask the person with AskUserQuestion for what is missing.
2. When people are still affected, say so first, before investigating: name the last deploy of the service and how it is rolled back, which only the person on call runs.
3. Hand the investigation to the sre agent with the agent tool: the incident, the service, its repositories, the window and how its signals are reached. Then check its evidence yourself: run one of its queries or commands again and read the code it names. Never take a cause on trust.
4. Write the bug the way the story skill writes a story, in `{folder}/stories/<incident>.md`: a title, what happened (impact and timeline), the evidence with its queries and links, the probable cause with `file:line` and how sure, acceptance criteria in Given/When/Then that include the regression test that would have caught it, what is out of scope and the open questions. Mask every secret, token and personal data copied from a log.
5. Present it whole to the person on call for approval with ExitPlanMode. Change what they ask and present it again. Nothing goes to the tracker before the approval.
6. After approval, create it in the tracker as a bug, linked to the incident's ticket when there is one, with the evidence attached with ConnectorAttach, and give its key. From there it follows the task flow like any other task.
7. Report the key, the probable cause and what is still unconfirmed, and propose what the harness should learn from it (a test, an alert or a rule) for the next retro.";

pub struct Incident;

impl Skill for Incident {
    fn name(&self) -> &'static str {
        "incident"
    }

    fn description(&self) -> &'static str {
        "Investigate a production incident read-only with the sre agent and turn it into a bug in the tracker."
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
    fn investigates_through_the_sre_agent_and_files_a_bug_only_after_approval() {
        assert_eq!(Incident.name(), "incident");
        let said = Incident.instructions();
        assert!(said.contains("You never fix, restart, roll back or run a runbook yourself"));
        assert!(said.find("When people are still affected") < said.find("the sre agent"));
        assert!(said.contains("Never take a cause on trust"));
        assert!(
            said.find("to the person on call for approval with ExitPlanMode")
                < said.find("create it in the tracker")
        );
        assert!(said.contains("regression test"));
    }
}
