use super::*;
use crate::workflows::read::tests::{FLOW_TEXT, kept};
use testkit::Memory;

#[test]
fn the_workspace_replaces_a_personal_workflow_of_the_same_name_and_a_broken_one_is_named() {
    let files = Memory::default();
    kept(&files, "/home/.agents/workflows/release", FLOW_TEXT);
    kept(&files, "/work/.agents/workflows/release", FLOW_TEXT);
    files
        .write("/work/.agents/workflows/broken/WORKFLOW.md", "nothing")
        .unwrap();
    files
        .write("/work/.agents/workflows/empty/notes.txt", "no workflow")
        .unwrap();
    let found = gathered(&files, &["/work".to_string()], "/home", "");
    assert_eq!(found.workflows.len(), 1);
    assert_eq!(
        found.named("release").map(|each| each.folder.as_str()),
        Some("/work/.agents/workflows/release")
    );
    assert_eq!(found.problems.len(), 1);
    assert!(found.problems[0].contains("/work/.agents/workflows/broken"));
}

#[test]
fn no_folder_means_no_workflow() {
    let files = Memory::default();
    assert_eq!(gathered(&files, &[], "", ""), Found::default());
}
