use sdk::Skill;

const INSTRUCTIONS: &str = "Have the change reviewed by independent agents before the pull requests, so they arrive clean.

1. Check first what a machine can check, with bash and `folder` set to each worktree of the task. Any failure stops the review: say what differs.
   - The frozen acceptance tests are untouched: `git log --format=%H -1 -- specs/changes/<task id>.frozen` gives the commit that froze them, and `git diff <that commit> HEAD -- <each path of the list>` prints nothing.
   - The spec is the one approved: `shasum -a 256 specs/changes/<task id>.md` matches the hash of the last spec approval in `.beta/audit/<task id>.jsonl`, in every repository.
   - The project's checks pass.
2. Collect the text of the spec and the diff of each task branch against its integration branch (`git diff origin/<integration branch>...HEAD`).
3. The policy of the spec decides who reviews: Autonomous, quality_reviewer alone; Guided and Draft-first, spec_reviewer, quality_reviewer and security_reviewer; Supervised, the same three, and the pull requests will ask the code owner to read them line by line.
4. Start the reviewers with the agent tool, in the same turn. Put the whole spec, the whole diff of every repository and the path of each worktree in each prompt, so they read the changed files there and check that the repositories agree on the contract, and nothing else: no summary of yours, nothing from this conversation, no opinion about the change. They run on the review model the person chose with /model.
5. Fix every finding marked must fix. A finding you believe is wrong is not dropped: report it to the person with your reason.
6. After fixing, run the project's checks again, then send the new diff to each reviewer that had a must-fix finding.
7. Repeat until every verdict is approved. After three rounds without that, stop and ask the person.
8. When two reviewers ask for opposite things, stop and ask the person.
9. Report the findings, what you fixed, and the last verdict of each reviewer.";

pub struct Review;

impl Skill for Review {
    fn name(&self) -> &'static str {
        "review"
    }

    fn description(&self) -> &'static str {
        "Have the change reviewed against its spec by three independent agents, then fix and review again."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_the_reviewers_only_the_spec_and_the_diff() {
        assert_eq!(Review.name(), "review");
        let said = Review.instructions();
        assert!(said.contains("nothing else"));
        assert!(
            said.find("frozen acceptance tests are untouched") < said.find("Start the reviewers")
        );
        assert!(said.contains("Autonomous, quality_reviewer alone"));
    }
}
