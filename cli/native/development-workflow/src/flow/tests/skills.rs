use super::said;
use toolbox::brand::fill;

fn at(text: &str, needle: &str) -> usize {
    text.find(needle).unwrap_or(usize::MAX)
}

#[test]
fn discover_scores_six_dimensions_and_maps_the_sum_to_a_depth() {
    let said = said("discover");
    assert!(said.contains("DD6: I<n> D<n> S<n> T<n> P<n> B<n> = <sum>, <depth>"));
    for depth in [
        "Skip, 6 to 8",
        "Focused, 9 to 11",
        "Structured, 12 to 14",
        "Iterative, 15 or more",
    ] {
        assert!(said.contains(depth), "{depth}");
    }
    assert!(said.contains("A sum of 6 to 8 that does not meet the Skip conditions is Focused"));
}

#[test]
fn discover_stabilizes_an_incident_first_and_rescores_after_each_session() {
    let said = said("discover");
    assert!(said.contains("load the incident skill instead"));
    assert!(said.contains("score DD6 again"));
    assert!(said.contains("never answer for someone absent"));
    assert!(said.contains("Discovered: yes"));
    assert!(at(&said, "score DD6 again") < at(&said, "ExitPlanMode"));
}

#[test]
fn story_asks_for_the_intent_first_and_creates_nothing_before_approval() {
    let said = said("story");
    assert!(at(&said, "Intent first") < at(&said, "Write the draft"));
    assert!(said.contains("Given, When, Then"));
    assert!(said.contains("Nothing goes to the tracker before this approval"));
    assert!(said.contains("ConnectorAttach"));
}

#[test]
fn task_stops_at_each_human_gate() {
    assert!(said("task").contains("Stop at every gate"));
}

#[test]
fn spec_ends_by_saying_whether_an_agent_can_take_it() {
    assert!(said("spec").contains("Ready for an agent: yes"));
}

#[test]
fn spec_reads_the_task_from_the_tracker_or_asks_for_a_paste() {
    let text = said("spec");
    assert!(text.contains("ConnectorGet"));
    assert!(text.contains("ask the person to paste the task"));
    assert!(text.contains(&fill("{folder}/.gitignore")));
    for policy in [
        "Blocked",
        "Supervised",
        "Draft-first",
        "Autonomous",
        "Guided",
    ] {
        assert!(text.contains(&format!("{policy}:")), "{policy}");
    }
    assert!(at(&text, "Supervised:") < at(&text, "Autonomous:"));
    assert!(text.contains("Nothing is implemented until the person approves"));
    assert!(text.contains("data-testid"));
}

#[test]
fn spec_asks_what_is_open_before_writing_and_keeps_each_pull_request_safe_alone() {
    let text = said("spec");
    let asked = at(&text, "Ask the person with AskUserQuestion");
    assert!(asked < at(&text, "Write `specs/changes/<task id>.md`"));
    assert!(text.contains("merged and deployed alone"));
    assert!(text.contains("expand and contract"));
}

#[test]
fn spec_is_written_once_in_the_specs_repository_with_every_submodule_up_to_date() {
    let text = said("spec");
    assert!(text.contains("git submodule update --init --remote"));
    assert!(text.contains("never commit a submodule's pointer"));
    assert!(text.contains("Never copy it into another repository"));
    assert!(text.contains("gh pr create --draft"));
}

#[test]
fn spec_starts_from_the_discovery_record_and_lets_its_scores_raise_review() {
    let text = said("spec");
    assert!(text.contains(&fill("{folder}/discovery/")));
    assert!(at(&text, "discovery record") < at(&text, "Write `specs/changes/<task id>.md`"));
    assert!(text.contains("scored T at 3, R is at least 2"));
    assert!(text.contains("When C is 3, add the context the agent must load"));
}

#[test]
fn scenarios_asks_the_qa_before_any_code_is_written() {
    let said = said("scenarios");
    assert!(said.contains("No code is written before this approval"));
    assert!(said.contains("the spec's approval never covers the scenarios"));
}

#[test]
fn automate_never_weakens_a_scenario_to_make_its_test_pass() {
    let said = said("automate");
    assert!(said.contains("Never weaken a scenario"));
    assert!(said.contains("Each one must fail now"));
    assert!(at(&said, "Each one must fail now") < at(&said, ".frozen"));
    assert!(said.contains("Write no code of the change itself"));
    assert!(said.contains("beside its worktree and outside it, so it is never committed"));
}

#[test]
fn implement_asks_for_evidence_for_every_criterion() {
    assert!(said("implement").contains("No criterion is done without the command you ran"));
}

#[test]
fn implement_hands_mechanical_steps_to_the_implementer_and_checks_its_work() {
    let text = said("implement");
    assert!(text.contains("to the implementer agent with a brief"));
    assert!(text.contains("Never take its report on trust"));
    assert!(text.contains("is not yours to change"));
    assert!(text.contains(".plan.md"));
    assert!(at(&text, "Load the mutation skill") < at(&text, "Load the run-and-check skill"));
}

#[test]
fn implement_raises_the_cirk_score_with_the_persons_approval_and_never_lowers_it() {
    let text = said("implement");
    assert!(text.contains("propose the new line and the policy it gives"));
    assert!(text.contains("go on under the new policy"));
    assert!(text.contains("A score is never lowered mid-task"));
}

#[test]
fn mutation_kills_or_explains_every_surviving_mutant_on_the_changed_lines_only() {
    let said = said("mutation");
    assert!(said.contains("git diff --unified=0"));
    assert!(said.contains("Never change what the pull request carries"));
    assert!(said.contains("A frozen acceptance test is never changed"));
    assert!(said.contains("without a test or a reason"));
    assert!(at(&said, "write or strengthen a unit test") < at(&said, "is equivalent"));
}

#[test]
fn review_hands_the_reviewers_only_the_spec_and_the_diff() {
    let said = said("review");
    assert!(said.contains("nothing else"));
    let started = at(&said, "Start the reviewers");
    assert!(at(&said, "frozen acceptance tests are untouched") < started);
    assert!(said.contains("Autonomous, quality_reviewer alone"));
    assert!(at(&said, "mutation.md") < started);
}

#[test]
fn deliver_never_merges_the_pull_request() {
    let said = said("deliver");
    assert!(said.contains("Never merge, never approve"));
    assert!(said.contains("at most twice for the same failing step"));
    assert!(said.contains("monitor tool until it is merged or closed"));
    assert!(said.contains("in the merge order of the spec"));
    assert!(said.contains("specs/archive/<date>-<task id>/"));
    assert!(said.contains("the mutation score of the changed lines"));
    assert!(at(&said, "gh pr ready") < at(&said, "It merges last"));
}

#[test]
fn cross_specs_changes_no_code_and_no_spec() {
    assert!(said("cross-specs").contains("Change no code and no spec"));
}

#[test]
fn release_never_merges_and_never_promotes() {
    assert!(said("release").contains("never promote anything between environments"));
}

#[test]
fn validate_leaves_the_approval_to_the_qa() {
    assert!(said("validate").contains("You do not approve the release"));
}

#[test]
fn retro_keeps_only_what_repeated_prefers_a_machine_check_and_never_ranks_people() {
    let said = said("retro");
    assert!(said.contains("at least twice"));
    assert!(said.contains("Calibrate the scales") && said.contains("Per DD6 depth"));
    assert!(at(&said, "Calibrate the scales") < at(&said, "Group what went wrong"));
    assert!(at(&said, "a test, a linter rule") < at(&said, "a line in `AGENTS.md`"));
    assert!(said.contains("baseline") && said.contains("never per person"));
    assert!(said.contains("Never merge"));
    assert!(said.contains("cost per accepted change"));
    assert!(said.contains(&fill("{name}.task.id")));
}

#[test]
fn incident_investigates_through_the_sre_agent_and_files_a_bug_only_after_approval() {
    let said = said("incident");
    assert!(said.contains("You never fix, restart, roll back or run a runbook yourself"));
    assert!(at(&said, "When people are still affected") < at(&said, "the sre agent"));
    assert!(said.contains("Never take a cause on trust"));
    let approved = at(
        &said,
        "to the person on call for approval with ExitPlanMode",
    );
    assert!(approved < at(&said, "create it in the tracker"));
    assert!(said.contains("regression test"));
}
