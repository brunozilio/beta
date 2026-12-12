use sdk::Skill;

const INSTRUCTIONS: &str = "Run mutation testing on the lines a change touched and deal with every mutant that survives. A mutant is a small change to the code, such as a flipped condition or a removed call; one that no test notices shows a test that is missing or too weak.

1. Find what changed: in each worktree of the task, `git diff --unified=0 origin/<integration branch>...HEAD` gives the files and the lines. Leave out tests, generated code, configuration and files with no logic.
2. Find how the repository runs mutation testing: the rules file (`AGENTS.md`) first. Otherwise use the tool of its stack: PIT for Java (`org.pitest:pitest-maven`, with `pitest-junit5-plugin` when the tests use JUnit 5; `info.solidsoft.pitest` on Gradle), StrykerJS for JavaScript and TypeScript (`@stryker-mutator/core` and the runner of its test framework), mutmut for Python.
3. Never change what the pull request carries to run it. When the build does not declare the tool, install it outside the files the change commits (`npm install --no-save`), or add it to the build file for the run and restore that file with `git checkout -- <file>` before any commit, and say which.
4. Mutate only the changed files, and only the changed lines when the tool takes them (StrykerJS `--mutate <file>:<from>-<to>`; PIT's `targetClasses` names the changed classes and its XML report gives each mutant's line), running the tests that cover them. Use Bash, with run_in_background: true when it takes long, and read the whole report.
5. Keep the mutants on changed lines that survived or that no test reached. For each one, write or strengthen a unit test that fails with the mutant and passes without it, then run the tool again on that file. A frozen acceptance test is never changed for it.
6. A mutant that cannot change what the code does, such as a bound no input reaches, is equivalent: keep it with one sentence saying why. Never delete or bend code only to kill a mutant.
7. Write the result to `specs/changes/<task id>.mutation.md` in the specs repository (the one at the root of the workspace or, when the root is no repository, the first in the merge order), one section per repository: the tool and the command, the score on the changed lines (killed out of all, the equivalent ones left out), each mutant killed with the test that kills it, and each equivalent one with its reason. No mutant on a changed line stays alive without a test or a reason.
8. Report the score per repository, the tests you added and the equivalent mutants.";

pub struct Mutation;

impl Skill for Mutation {
    fn name(&self) -> &'static str {
        "mutation"
    }

    fn description(&self) -> &'static str {
        "Run mutation testing on the changed lines and kill or explain every surviving mutant."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kills_or_explains_every_surviving_mutant_on_the_changed_lines_only() {
        assert_eq!(Mutation.name(), "mutation");
        let said = Mutation.instructions();
        assert!(said.contains("git diff --unified=0"));
        assert!(said.contains("Never change what the pull request carries"));
        assert!(said.contains("A frozen acceptance test is never changed"));
        assert!(said.contains("without a test or a reason"));
        assert!(said.find("write or strengthen a unit test") < said.find("is equivalent"));
    }
}
