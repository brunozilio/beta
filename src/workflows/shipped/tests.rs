use super::*;
use crate::workflows::gathered;
use crate::workflows::read::tests::{DOCUMENT_TEXT, FLOW_TEXT, kept as written};
use testkit::Memory;

fn release() -> Shipped {
    Shipped {
        name: "release".to_string(),
        document: DOCUMENT_TEXT.to_string(),
        flow: FLOW_TEXT.to_string(),
    }
}

fn installed_plugin(files: &Memory, plugin: &str) {
    files
        .write(&format!("/beta/plugins/{plugin}/plugin.toml"), "name = 'x'")
        .unwrap();
}

#[test]
fn a_plugins_workflows_are_kept_and_read_back_while_it_is_installed() {
    let files = Memory::default();
    installed_plugin(&files, "ops");
    shelve(&files, "/beta", "ops", &[release()]).unwrap();
    let found = shipped(&files, "/beta");
    assert_eq!(found.problems, Vec::<String>::new());
    assert_eq!(found.workflows.len(), 1);
    assert_eq!(found.workflows[0].name, "release");
    assert_eq!(
        found.workflows[0].folder,
        "/beta/workflows/plugins/ops.json"
    );
}

#[test]
fn a_removed_plugins_workflows_are_left_out() {
    let files = Memory::default();
    shelve(&files, "/beta", "ops", &[release()]).unwrap();
    assert_eq!(shipped(&files, "/beta"), Found::default());
}

#[test]
fn a_plugin_that_ships_nothing_more_leaves_nothing_behind() {
    let files = Memory::default();
    installed_plugin(&files, "ops");
    shelve(&files, "/beta", "ops", &[release()]).unwrap();
    shelve(&files, "/beta", "ops", &[]).unwrap();
    assert!(!files.exists("/beta/workflows/plugins/ops.json"));
    assert!(shelve(&files, "/beta", "../x", &[release()]).is_err());
}

#[test]
fn a_broken_shipped_workflow_is_named_and_the_others_kept() {
    let files = Memory::default();
    installed_plugin(&files, "ops");
    let broken = Shipped {
        name: "Bad".to_string(),
        ..release()
    };
    shelve(&files, "/beta", "ops", &[broken, release()]).unwrap();
    let found = shipped(&files, "/beta");
    assert_eq!(found.workflows.len(), 1);
    assert_eq!(found.problems.len(), 1);
    assert!(found.problems[0].contains("Bad"));
}

#[test]
fn the_persons_and_the_repositorys_workflows_replace_a_plugins_one() {
    let files = Memory::default();
    installed_plugin(&files, "ops");
    shelve(&files, "/beta", "ops", &[release()]).unwrap();
    let only = gathered(&files, &[], "/home", "/beta");
    assert_eq!(
        only.named("release").map(|each| each.folder.as_str()),
        Some("/beta/workflows/plugins/ops.json")
    );
    written(&files, "/home/.agents/workflows/release", FLOW_TEXT);
    let personal = gathered(&files, &[], "/home", "/beta");
    assert_eq!(personal.workflows.len(), 1);
    assert_eq!(
        personal.named("release").map(|each| each.folder.as_str()),
        Some("/home/.agents/workflows/release")
    );
}
