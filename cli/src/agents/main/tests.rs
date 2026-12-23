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
fn the_prompt_hands_a_step_to_an_offered_agent_and_verifies_it() {
    assert!(INSTRUCTIONS.contains("When an agent offered to you fits a step"));
    assert!(INSTRUCTIONS.contains("run the tests yourself before you trust its report"));
    assert!(INSTRUCTIONS.contains("Do yourself a task that is small"));
    assert!(!INSTRUCTIONS.contains("small or unclear task"));
}

#[test]
fn the_prompt_says_when_to_map_grep_or_hand_a_search_to_an_agent() {
    assert!(INSTRUCTIONS.contains("In code you do not know, start with RepoMap."));
    assert!(INSTRUCTIONS.contains("go straight to Grep or Glob"));
    assert!(INSTRUCTIONS.contains("hand it to a searching agent offered to you"));
    assert!(!INSTRUCTIONS.contains("explore"));
}

#[test]
fn the_prompt_names_no_agent_or_skill_it_may_not_have() {
    for name in [
        "plan agent",
        "implementer",
        "task skill",
        "task flow",
        "reviewer",
    ] {
        assert!(!INSTRUCTIONS.contains(name), "{name}");
    }
    assert!(INSTRUCTIONS.contains("When a skill offered to you covers the request"));
}
