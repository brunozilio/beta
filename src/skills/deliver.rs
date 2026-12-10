use sdk::Skill;

const INSTRUCTIONS: &str = "Open the pull requests of a reviewed change and follow their checks. You never merge them: a person does.

1. Work in the task's worktrees, `.beta/worktrees/<task id>` in each repository: run every command with bash and `folder` set to one of them. Confirm the reviewers the policy asks for approved and every working tree is clean. If not, stop and say what is missing.
2. In each repository, bring the integration branch in: `git fetch`, then merge it into the task branch. Resolve a conflict only when the intent of both sides is clear from the code and the spec; otherwise stop and ask the person.
3. Run the project's checks again after the merge and read the whole output. Check again, as the review skill does, that the frozen acceptance tests are untouched and that the spec is the one approved.
4. The change spec ends here. Make sure what lasts is in the living description of each service, keep the text of the spec, its scenarios and the audit trail for the pull requests, and delete `specs/changes/<task id>.*` in the last commit.
5. Push each task branch and open its pull request against the integration branch with `gh pr create`, one repository at a time in the merge order of the spec. When `gh` is missing or not signed in, stop and ask the person to install it and run `gh auth login`. Title: the task id and the intent. Body:
   - the spec, and each acceptance criterion with the test that proves it;
   - the CIRK line and its policy and, under Supervised, a line asking the code owner to read the change line by line;
   - the approvals: each line of `.beta/audit/<task id>.jsonl`, as gate, who, when and hashes;
   - the rollback and the output of the checks;
   - the models that wrote and reviewed the change;
   - with several repositories, the merge order, the address of each other pull request and the ones this one waits for.
6. Read the pipeline with `gh pr checks` and the comments with `gh pr view --comments`. Fix what they report on the same branch, run the checks and push again, at most twice for the same failing step; after the second attempt, stop and hand it to the person with the step and its output.
7. When the tracker is connected, attach the audit trail to the task with connector_attach and add a comment with the address of each pull request.
8. Never merge, never approve, never push to the integration or release branches, never force a push.
9. Report the address of each pull request and the state of its checks, in merge order, and say that the worktrees can be removed with `git worktree remove` once the pull requests are merged.";

pub struct Deliver;

impl Skill for Deliver {
    fn name(&self) -> &'static str {
        "deliver"
    }

    fn description(&self) -> &'static str {
        "Open the pull request for a reviewed change and follow its checks. Never merges."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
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
        assert!(said.contains("in the merge order of the spec"));
        assert!(said.contains(".beta/audit/<task id>.jsonl"));
    }
}
