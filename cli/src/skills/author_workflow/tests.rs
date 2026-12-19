use super::*;

#[test]
fn the_instructions_name_the_folder_and_the_variables_of_this_program() {
    let text = AuthorWorkflow.instructions();
    assert!(!text.contains("{folder}") && !text.contains("{name_upper}"));
    assert!(text.contains(&format!("{}/workflows/<name>/", toolbox::brand::folder())));
    let variable = sys::brand::variable("WORKFLOW_INPUT");
    assert!(text.contains(&variable), "{variable}");
    assert!(text.contains("{{input.args}}"));
}

#[test]
fn every_mode_the_instructions_name_exists() {
    for mode in ["default", "accept_edits", "plan", "bypass"] {
        assert!(crate::modes::named(mode).is_ok(), "{mode}");
    }
}
