use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Open the pull request that takes the integration branch to the release branch and follow its checks. You never merge it and you never promote anything between environments.

1. Confirm with the person which tasks go in this release and that the pull request of each one is merged in the integration branch.
2. Run a plain `git fetch`, then `git log origin/<release branch>..origin/<integration branch> --oneline`, and list what the release carries. Report anything outside the tasks named before going on.
3. Open the pull request from the integration branch to the release branch with `gh pr create`, run with bash and `folder` set to `{folder}`. When `gh` is missing or not signed in, stop and ask the person to install it and run `gh auth login`. Body: the tasks, each with the intent of its spec, its test cases and its CIRK line and policy.
4. Follow the pull request with the monitor tool until it is merged or closed, as the note after `gh pr create` says, and on each of its notes read the pipeline with `gh pr checks` and the comments on the pull request: the quality gate, the security scan and the automated review. A finding is fixed on a task branch, through its own pull request to the integration branch, never on the release branch.
5. Report the address of the pull request, the state of each check and every finding with the task it belongs to. A person merges, and the pipeline deploys.";

pub struct Release;

impl Skill for Release {
    fn name(&self) -> &'static str {
        "release"
    }

    fn description(&self) -> &'static str {
        "Open the pull request from the integration branch to the release branch and follow its checks. Never merges."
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
    fn never_merges_and_never_promotes() {
        assert_eq!(Release.name(), "release");
        assert!(
            Release
                .instructions()
                .contains("never promote anything between environments")
        );
    }
}
