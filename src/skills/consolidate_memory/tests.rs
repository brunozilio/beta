use super::*;

#[test]
fn only_the_agent_calls_it_and_it_points_to_the_memory_folder_of_the_workspace() {
    assert!(!ConsolidateMemory.user_invocable());
    let text = ConsolidateMemory.instructions();
    assert!(text.contains(&toolbox::brand::fill("`{folder}/memory/`")));
    assert!(
        text.contains("## Phase 1: Take stock") && text.contains("Finish with a short summary")
    );
}
