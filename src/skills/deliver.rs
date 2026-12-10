use sdk::Skill;

const INSTRUCTIONS: &str = "Open the pull request for a reviewed change and follow its checks. You never merge it: a person does.

1. Work in the task's worktree, `.beta/worktrees/<task id>`: run every command with bash and `folder` set to it. Confirm the three reviewers approved and the working tree is clean. If not, stop and say what is missing.
2. Bring the integration branch in: `git fetch`, then merge it into the task branch. Resolve a conflict only when the intent of both sides is clear from the code and the spec; otherwise stop and ask the person.
3. Run the project's checks again after the merge and read the whole output.
4. The change spec ends here. Make sure what lasts is in the living description of each service, keep the text of the spec for the pull request, and delete `specs/changes/<task id>.md` and its `.scenarios.md` in the last commit.
5. Push the task branch and open the pull request against the integration branch with `gh pr create`; when `gh` is missing or not signed in, open it with connector_post on the code host connector, the way its description says. Title: the task id and the intent. Body: the spec, each acceptance criterion with the test that proves it, and the output of the checks.
6. Read the pipeline with `gh pr checks` and the comments on the pull request, or with connector_get on the code host connector when `gh` is not there. Fix what they report on the same branch, run the checks, push again.
7. Never merge, never approve, never push to the integration or release branches, never force a push.
8. Report the address of the pull request and the state of its checks, and say that the worktree can be removed with `git worktree remove` once the pull request is merged.";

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
    }
}
