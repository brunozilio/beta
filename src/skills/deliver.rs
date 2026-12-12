use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Open the pull requests of a reviewed change and follow their checks. You never merge them: a person does.

1. Work in the task's worktrees, `{folder}/worktrees/<task id>` in the specs repository (the one at the root of the workspace or, when the root is no repository, the first in the merge order) and in each repository the spec lists: run every command with bash and `folder` set to one of them. Confirm the reviewers the policy asks for approved and every working tree is clean. If not, stop and say what is missing.
2. In each repository, bring the integration branch in: `git fetch`, then merge it into the task branch. Resolve a conflict only when the intent of both sides is clear from the code and the spec; otherwise stop and ask the person.
3. Run the project's checks again after the merge and read the whole output. Check again, as the review skill does, that the frozen acceptance tests are untouched.
4. The change spec ends here, in the specs repository: make sure what lasts is in the living description of each service, then move `specs/changes/<task id>.*` to `specs/archive/<date>-<task id>/`, the date as `YYYY-MM-DD`, with `git mv` in the last commit there. The frozen lists stay beside the worktrees and are never committed.
5. Push the task branch of each repository with code in this task and open its pull request against the integration branch with `gh pr create`, one repository at a time in the merge order of the spec. When `gh` is missing or not signed in, stop and ask the person to install it and run `gh auth login`. Title: the task id and the intent. Body:
   - the address of the spec (its pull request in the specs repository, or the file there), what its Services say about this repository, and each acceptance criterion this repository proves with the test that proves it;
   - the mutation score of the changed lines in this repository and its equivalent mutants with their reasons, from `specs/changes/<task id>.mutation.md`;
   - the CIRK line and its policy and, under Supervised, a line asking the code owner to read the change line by line;
   - the rollback and the output of the checks;
   - the models that wrote and reviewed the change;
   - with several repositories, the merge order, the address of each other pull request and the ones this one waits for.
6. When the specs repository has no code in this task, its pull request is the draft the spec opened (open it with `gh pr create --draft` when it is missing): push its branch, add the address of every other pull request to its body with `gh pr edit`, and mark it ready with `gh pr ready`. It merges last, after the code it describes.
7. Follow each pull request with the monitor tool until it is merged or closed, as the note after `gh pr create` says, and on each of its notes read the pipeline with `gh pr checks` and the comments with `gh pr view --comments`. Fix what they report on the same branch, run the checks and push again, at most twice for the same failing step; after the second attempt, stop and hand it to the person with the step and its output.
8. When the tracker is connected, add a comment to the task with the address of each pull request.
9. Never merge, never approve, never push to the integration or release branches, never force a push.
10. Report the address of each pull request and the state of its checks, in merge order, and say that once they are merged the person can remove the worktrees with `git worktree remove` and the lists `{folder}/worktrees/<task id>.frozen`.";

pub struct Deliver;

impl Skill for Deliver {
    fn name(&self) -> &'static str {
        "deliver"
    }

    fn description(&self) -> &'static str {
        "Open the pull request for a reviewed change and follow its checks. Never merges."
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
    fn never_merges_the_pull_request() {
        assert_eq!(Deliver.name(), "deliver");
        assert!(
            Deliver
                .instructions()
                .contains("Never merge, never approve")
        );
        let said = Deliver.instructions();
        assert!(said.contains("at most twice for the same failing step"));
        assert!(said.contains("monitor tool until it is merged or closed"));
        assert!(said.contains("in the merge order of the spec"));
        assert!(said.contains("specs/archive/<date>-<task id>/"));
        assert!(said.contains("the mutation score of the changed lines"));
        assert!(said.find("gh pr ready") < said.find("It merges last"));
    }
}
