use sdk::Skill;

const INSTRUCTIONS: &str = "Write the change spec for one task and stop for approval. Do not write code.

1. Get the task: its id in the tracker (such as ABC-123) and its full text. Call connector_get with no arguments to see the connected services, then read the task from the tracker the way its description says (for an MCP service, list its tools with connector_get and run one with connector_call), and read the pages and the designs the task links to when the wiki and the design tool are connected. With no tracker connected, or when the call fails, say why and ask the person to paste the task.
2. Open the task's worktree in each repository it touches, when it is not there yet: write the file `.beta/.gitignore` holding the one line `*`, then run `git worktree add .beta/worktrees/<task id> -b <task id> origin/<integration branch>` (`develop` when the repository has one). Everything you write goes inside the worktree; the main checkout is never edited.
3. Read before you write: the repository's rules file (`AGENTS.md` at its root), the living description of each service the task touches (`specs/<service>.md`, when it exists) and the code the change will meet.
4. Write `specs/changes/<task id>.md` inside the worktree with these sections, in this order:
   - Intent: what the person asking wants and why, in two or three sentences.
   - Acceptance criteria: numbered, each one checkable by a test or a command, starting from the story's own; never drop one, and changing one is an open question for the person who owns the product.
   - Contract: every API, message or schema that crosses a service boundary, with field names and types. Write `none` when the change stays inside one service.
   - Services: each repository touched, what changes there, and the order to merge them.
   - Test scenarios: numbered, each tied to the criteria it proves, failure paths included.
   - Touches: the modules, contracts and parts of the living descriptions this change modifies, so that specs that overlap can be found.
   - Risk: low, medium or high, with one sentence of reason. Money, personal data, authentication and contracts between services are never low.
   - Open questions: what only a person can answer.
5. Never fill a gap with a guess. A missing rule is an open question.
6. The spec is ready for an agent only when every criterion is testable, the contract is complete, the services are listed and no question is open. End the file with the line `Ready for an agent: yes` or `Ready for an agent: no`.
7. Show the spec and ask for approval with ask_user. Nothing is implemented until the person approves.";

pub struct Spec;

impl Skill for Spec {
    fn name(&self) -> &'static str {
        "spec"
    }

    fn description(&self) -> &'static str {
        "Write the change spec for one task from the tracker and stop for approval."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_the_spec_by_saying_whether_an_agent_can_take_it() {
        assert_eq!(Spec.name(), "spec");
        assert!(Spec.instructions().contains("Ready for an agent: yes"));
    }

    #[test]
    fn reads_the_task_from_the_tracker_or_asks_for_a_paste() {
        let text = Spec.instructions();
        assert!(text.contains("connector_get"));
        assert!(text.contains("ask the person to paste the task"));
        assert!(text.contains(".beta/.gitignore"));
    }
}
