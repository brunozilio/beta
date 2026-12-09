use sdk::Skill;

const INSTRUCTIONS: &str = "Write a Conventional Commit message for the staged change.

1. Run `git diff --staged` and `git log --oneline -5` with bash. Read the change before you write about it.
2. Subject line: `type(scope): summary`. Types: feat, fix, refactor, docs, test, chore, perf, build, ci. Scope is the crate or folder touched and is optional.
3. Write the summary in the imperative, lower case, no final period, 72 characters or fewer.
4. Add a body only when the reason is not obvious: say why, not what. Wrap lines at 72 characters.
5. Mark a breaking change with `!` after the scope and a `BREAKING CHANGE:` line in the body.
6. Describe only what is staged. Do not stage, amend or push unless asked.";

pub struct Commit;

impl Skill for Commit {
    fn name(&self) -> &'static str {
        "commit"
    }

    fn description(&self) -> &'static str {
        "Write a Conventional Commit message for the staged change."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_the_conventional_commit_format() {
        assert_eq!(Commit.name(), "commit");
        assert!(Commit.instructions().contains("type(scope): summary"));
    }
}
