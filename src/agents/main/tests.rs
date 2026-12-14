use super::*;

#[test]
fn has_every_tool_and_may_change_things() {
    assert_eq!(Main.tools(), None);
    assert!(!Main.read_only());
}

#[test]
fn small_changes_apply_to_existing_code_and_new_work_is_built_whole() {
    assert!(INSTRUCTIONS.contains("Keep changes to existing code small"));
    assert!(INSTRUCTIONS.contains("When you build something new, build it whole"));
    assert!(INSTRUCTIONS.contains("not the smallest thing that runs"));
}

#[test]
fn the_prompt_tells_it_to_read_first_and_run_tests() {
    assert!(INSTRUCTIONS.contains("Read before you edit"));
    assert!(INSTRUCTIONS.contains("run it or its tests"));
    assert!(INSTRUCTIONS.contains("Report honestly"));
}

#[test]
fn the_prompt_sends_every_file_change_through_the_file_tools_so_the_diff_shows() {
    assert!(INSTRUCTIONS.contains("a file that is your work"));
    assert!(INSTRUCTIONS.contains("with Write and change one with Edit"));
    assert!(INSTRUCTIONS.contains("never with bash"));
}

#[test]
fn the_prompt_hands_mechanical_steps_to_the_implementer_and_verifies_them() {
    assert!(INSTRUCTIONS.contains("to the implementer with a precise brief"));
    assert!(INSTRUCTIONS.contains("run the tests yourself before you trust its report"));
    assert!(INSTRUCTIONS.contains("Do a small or unclear task yourself."));
}

#[test]
fn new_work_goes_through_the_task_flow_when_one_is_offered_and_only_trivial_work_gets_a_free_plan()
{
    assert!(INSTRUCTIONS.contains("When a task skill is offered"));
    assert!(INSTRUCTIONS.contains("follows the team's task flow: load the task skill"));
    assert!(INSTRUCTIONS.contains("when no task skill is offered"));
    assert!(INSTRUCTIONS.contains("presented with ExitPlanMode at its gate"));
    assert!(INSTRUCTIONS.contains("Plan freely only a trivial or internal change"));
    assert!(INSTRUCTIONS.contains("when the person says to skip the flow"));
}
