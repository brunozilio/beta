use sdk::Skill;

const INSTRUCTIONS: &str = "Write the change spec for one task and stop for approval. Do not write code.

1. Get the task: its id in the tracker (such as ABC-123) and its full text. First write the file `.beta/.gitignore` holding the one line `*`. Then read the task from Jira with bash, `folder` set to `.beta`: `curl -sS -f -H \"Authorization: Bearer $JIRA_TOKEN\" \"$JIRA_URL/rest/api/2/issue/<task id>?fields=summary,description,issuetype,labels,components,issuelinks\"`. When JIRA_USER is set, replace the header with `-u \"$JIRA_USER:$JIRA_TOKEN\"`. Write the variables exactly as shown, never their values, and never print them. If the variables are not set or the call fails, say why and ask the person to paste the task.
2. Open the task's worktree in each repository it touches, when it is not there yet: run `git worktree add .beta/worktrees/<task id> -b <task id> origin/<integration branch>` (`develop` when the repository has one). Everything you write goes inside the worktree; the main checkout is never edited.
3. Read before you write: the repository's rules file, the living description of each service the task touches (`specs/<service>.md`, when it exists) and the code the change will meet.
4. Write `specs/changes/<task id>.md` inside the worktree with these sections, in this order:
   - Intent: what the person asking wants and why, in two or three sentences.
   - Acceptance criteria: numbered, each one checkable by a test or a command.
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
    fn reads_the_task_from_jira_without_ever_writing_the_token() {
        let text = Spec.instructions();
        assert!(text.contains("$JIRA_URL/rest/api/2/issue/<task id>"));
        assert!(text.contains("never their values"));
        assert!(text.contains("ask the person to paste the task"));
    }
}
