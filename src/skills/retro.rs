use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Run the harness retrospective, once a week: turn what went wrong twice into a rule a machine enforces, and measure the flow. Change no product code.

1. Gather the week, from the repositories of the workspace, with bash: the pull requests updated in the last seven days (`gh pr list --state all --search \"updated:>=<date>\" --json number,title,state,createdAt,mergedAt,url`), the review comments and the findings of the reviewers in each (`gh pr view <number> --comments`), the failed runs of the pipeline (`gh pr checks <number>`), and what the person tells you.
2. Measure, per repository and in total: pull requests merged, the time from the first commit to the merge (median and the slowest), the review rounds, the pipeline fixes after the pull request was opened, the pull requests reopened or fixed again after the merge (rework), the failures found in homologation (escaped defects), the tasks per CIRK policy, and the cost per accepted change: the credits or estimated cost of the model calls of each merged pull request's task (its branch is the task id), summed from the telemetry the team's sessions send, where every span carries `{name}.task.id`, read through its connector when ConnectorGet lists one; give the total and the median per merged pull request, against the weeks before. Without telemetry, say so and leave the cost out: the spend one person's sessions keep is never the team's number. On the first run, measure the four weeks before the pilot the same way: that is the baseline. Run mutation testing on the whole base of each repository too, with the tool the mutation skill names and Bash with run_in_background: true since it takes long, and give the score per repository against the week before; the mutants that survived in code changed that week are a cause like any other. Write the numbers to `{folder}/retro/<date>.md`, never per person.
3. Calibrate the scales. For each task merged in the week, read the CIRK line of its spec (the last one when it was raised mid-task) and its DD6 lines and discovery sessions. Per CIRK policy, and per value of each dimension, give the review rounds, the time to merge, the rework, the rollbacks and the escaped defects; name every score raised mid-task. Per DD6 depth, give how often the score moved between the first and the last DD6 line, the sessions each depth plans against those held and the tasks whose spec came back with open questions, a wrong criterion or rework traced to something discovery skipped. A pattern seen at least twice (Autonomous tasks reworked, Skip tasks whose spec changed after approval, a dimension that never told tasks apart) is a cause like any other, and its fix is a change to the scale's definitions or thresholds in the spec or discover skill.
4. Group what went wrong by cause, and keep only what happened at least twice.
5. For each cause choose the strongest fix, in this order: a test, a linter rule or a check in the repository; a hook or guardrail the harness runs; a change to a flow skill; a line in `AGENTS.md` only when no machine can check it. `AGENTS.md` stays under 100 lines: a rule no failure justifies goes away.
6. Propose the fixes with AskUserQuestion, each with its evidence (the pull requests where it happened), the change and where it goes. Do only what the person approves.
7. Make each approved change in a worktree of its repository and open its pull request with `gh pr create`. Never merge it.
8. Report the numbers against the baseline, the causes found, the fixes proposed and the pull requests opened.";

pub struct Retro;

impl Skill for Retro {
    fn name(&self) -> &'static str {
        "retro"
    }

    fn description(&self) -> &'static str {
        "Weekly harness retrospective: measure the flow against its baseline and turn what went wrong twice into a rule a machine enforces."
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
    fn keeps_only_what_repeated_prefers_a_machine_check_and_never_ranks_people() {
        let said = Retro.instructions();
        assert!(said.contains("at least twice"));
        assert!(said.contains("Calibrate the scales") && said.contains("Per DD6 depth"));
        assert!(said.find("Calibrate the scales") < said.find("Group what went wrong"));
        assert!(said.find("a test, a linter rule") < said.find("a line in `AGENTS.md`"));
        assert!(said.contains("baseline") && said.contains("never per person"));
        assert!(said.contains("Never merge"));
        assert!(
            said.contains("cost per accepted change")
                && said.contains(&sys::brand::fill("{name}.task.id"))
        );
    }
}
