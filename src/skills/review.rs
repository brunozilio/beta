use sdk::Skill;

const INSTRUCTIONS: &str = "Have the change reviewed by three independent agents before the pull request, so the pull request arrives clean.

1. Collect two things: the text of the spec and the diff of the task branch against the integration branch, taken with bash and `folder` set to the task's worktree (`git diff origin/<integration branch>...HEAD`).
2. Start spec_reviewer, quality_reviewer and security_reviewer with the agent tool, in the same turn. Put the whole spec, the whole diff and the path of the worktree in each prompt, so they read the changed files there, and nothing else: no summary of yours, nothing from this conversation, no opinion about the change.
3. Fix every finding marked must fix. A finding you believe is wrong is not dropped: report it to the person with your reason.
4. After fixing, run the project's checks again, then send the new diff to each reviewer that had a must-fix finding.
5. Repeat until every verdict is approved. After three rounds without that, stop and ask the person.
6. When two reviewers ask for opposite things, stop and ask the person.
7. Report the findings, what you fixed, and the last verdict of each reviewer.";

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
        assert!(Review.instructions().contains("nothing else"));
    }
}
