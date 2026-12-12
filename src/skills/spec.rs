use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Write the change spec for one task and stop for approval. Do not write code.

1. Get the task: its id in the tracker (such as ABC-123) and its full text. Call ConnectorGet with no arguments to see the connected services, then read the task from the tracker the way its description says (for an MCP service, list its tools with ConnectorGet and run one with ConnectorCall), and read the pages and the designs the task links to when the wiki and the design tool are connected. With no tracker connected, or when the call fails, say why and ask the person to paste the task.
2. Bring the repositories up to date and open the task's worktrees. When the root of the workspace holds `.gitmodules`, run `git submodule update --init --remote` there first, so each submodule is at the tip of the branch `.gitmodules` names; never commit a submodule's pointer. The specs repository is the one at the root of the workspace or, when the root is no repository, the first in the merge order: the spec, its scenarios, its plan and the living descriptions live there and nowhere else. In the specs repository and in each repository the task touches, when the worktree is not there yet, write the file `{folder}/.gitignore` holding the lines `/*`, `!/settings.json`, `!/hooks`, `!/skills` and `!/agents` when it is missing or holds only `*`, run `git fetch`, then `git worktree add {folder}/worktrees/<task id> -b <task id> origin/<integration branch>` (`develop` when the repository has one). Everything you write goes inside the worktrees; the main checkouts are never edited.
3. Read before you write: the discovery record `{folder}/discovery/<task id or short name>.md` when it exists, whose findings are where the spec starts and whose decisions are not asked again, each repository's rules file (`AGENTS.md` at its root), the living description of each service the task touches (`specs/<service>.md` in the specs repository, when it exists) and the code the change will meet. Hand wide reading across repositories to the explore agent and keep its summary.
4. Ask before you write. List what the story, the designs and the code leave open: a rule written nowhere, a criterion no test can check, a contract field nobody named, a case the story does not cover. Ask the person with AskUserQuestion, a few questions at a time, each with the options you see and the one you recommend, and wait for the answers. What the person cannot answer now goes under Open questions; never fill a gap with a guess.
5. Write `specs/changes/<task id>.md` in the worktree of the specs repository, with these sections, in this order:
   - Intent: what the person asking wants and why, in two or three sentences.
   - Acceptance criteria: numbered, each one checkable by a test or a command, starting from the story's own; never drop one, and changing one is an open question for the person who owns the product.
   - Contract: every API, message or schema that crosses a service boundary, with field names and types; and for each screen the scenarios touch, its route and the selector of every element they use (the attribute the repository uses for tests, such as `data-testid`, with its value), so the tests can be written before the screen exists. Write `none` when nothing crosses a boundary and no screen changes.
   - Services: each repository touched, what changes there, the order to merge them with its reason (a contract is published before it is consumed), and how each pull request stays safe when it is merged and deployed alone, since each repository has its own pipeline: the new is added beside the old and the old goes only after every consumer moved (expand and contract), or a feature flag keeps the change off. Removing or renaming what another repository still uses is a later task of its own.
   - Test scenarios: numbered, each tied to the criteria it proves, failure paths, limits and permissions included.
   - Touches: the modules, contracts and parts of the living descriptions this change modifies, so that specs that overlap can be found.
   - CIRK: when there is a discovery record, its first and last `DD6:` lines and the line `Discovery sessions: <n>`, the sessions it held, since the record stays out of git and the spec is what the team keeps; then the line `CIRK: C<n> I<n> R<n> K<n> = <sum>, <policy>`, then one sentence of reason for each score. When C is 3, add the context the agent must load before any edit: the files, the living descriptions and the discovery record, by path.
   - Rollback: how to undo the change in production (a revert, a feature flag, the reverse of a migration); `revert` is enough when K is 1.
   - Open questions: what only a person can answer.
6. Score CIRK from 1 to 3 on each dimension, from what you read:
   - C, context: 1 one documented module; 2 several modules of one service, or rules written nowhere; 3 several services, or opaque legacy.
   - I, iteration: 1 clear and done in one pass; 2 a few rounds of adjustment expected; 3 an ambiguous algorithm or a screen still being explored.
   - R, review: 1 the tests and linters cover all a reviewer would check; 2 business rules a person must read; 3 subtle business rules, security, money or a contract between services.
   - K, rollout risk: 1 internal and reversible; 2 people see it, undone by a revert or a flag; 3 payments, a data migration, authentication, personal data or a regulatory duty.
   Money, personal data, authentication and contracts between services are never scored 1 on R or K. When the discovery record scored T at 3, R is at least 2, since a person must judge the outcome; when it scored D at 3, R is at least 2 too, and the domain expert is among the reviewers.
7. The policy is the first of these that matches:
   - Blocked: the sum is 12. Propose how to split the task into smaller ones and stop.
   - Supervised: the sum is 10 or more, or K is 3. A plan is approved before any edit, the rollback is written, and the code owner reads each pull request line by line.
   - Draft-first: I or R is 3. A plan is approved before any edit.
   - Autonomous: the sum is 4 or 5 and R is 1. One reviewer reads the change.
   - Guided: anything else. The whole flow and three reviewers.
8. The spec is ready for an agent only when every criterion is testable, the contract is complete, the services are listed, each safe to merge alone, CIRK is scored and no question is open. End the file with the line `Ready for an agent: yes` or `Ready for an agent: no`.
9. The spec is written once, in the specs repository. Never copy it into another repository: each pull request of the task points to it.
10. Present the whole spec, with the CIRK line and its policy, with ExitPlanMode, and change what the person asks until they approve it. Nothing is implemented until the person approves. After approval, commit it on the task branch of the specs repository with `docs: add the spec of <task id>`. When the specs repository has no code to change in this task, push that branch and open a draft pull request against its integration branch with `gh pr create --draft`, titled `<task id>: spec` and holding the intent, so the team reads the spec before the code; when the tracker is connected, add its address to the task in a comment.";

pub struct Spec;

impl Skill for Spec {
    fn name(&self) -> &'static str {
        "spec"
    }

    fn description(&self) -> &'static str {
        "Write the change spec for one task from the tracker and stop for approval."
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
    fn ends_the_spec_by_saying_whether_an_agent_can_take_it() {
        assert_eq!(Spec.name(), "spec");
        assert!(Spec.instructions().contains("Ready for an agent: yes"));
    }

    #[test]
    fn reads_the_task_from_the_tracker_or_asks_for_a_paste() {
        let text = Spec.instructions();
        assert!(text.contains("ConnectorGet"));
        assert!(text.contains("ask the person to paste the task"));
        assert!(text.contains(&sys::brand::fill("{folder}/.gitignore")));
        for policy in [
            "Blocked",
            "Supervised",
            "Draft-first",
            "Autonomous",
            "Guided",
        ] {
            assert!(text.contains(&format!("{policy}:")), "{policy}");
        }
        assert!(text.find("Supervised:") < text.find("Autonomous:"));
        assert!(
            text.contains("Nothing is implemented until the person approves")
                && text.contains("data-testid")
        );
    }

    #[test]
    fn asks_what_is_open_before_writing_and_keeps_each_pull_request_safe_alone() {
        let text = Spec.instructions();
        let asked = text.find("Ask the person with AskUserQuestion");
        let written = text.find("Write `specs/changes/<task id>.md`");
        assert!(asked.is_some() && asked < written);
        assert!(text.contains("merged and deployed alone"));
        assert!(text.contains("expand and contract"));
    }

    #[test]
    fn writes_the_spec_once_in_the_specs_repository_with_every_submodule_up_to_date() {
        let text = Spec.instructions();
        assert!(text.contains("git submodule update --init --remote"));
        assert!(text.contains("never commit a submodule's pointer"));
        assert!(text.contains("Never copy it into another repository"));
        assert!(text.contains("gh pr create --draft"));
    }

    #[test]
    fn starts_from_the_discovery_record_and_lets_its_scores_raise_review() {
        let text = Spec.instructions();
        assert!(text.contains(&sys::brand::fill("{folder}/discovery/")));
        assert!(text.find("discovery record") < text.find("Write `specs/changes/<task id>.md`"));
        assert!(text.contains("scored T at 3, R is at least 2"));
        assert!(text.contains("When C is 3, add the context the agent must load"));
    }
}
