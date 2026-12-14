use super::{dependency_lines, dependency_name, locked_sources, shared_dependency_lines};

#[test]
fn dependency_lines_come_only_from_dependency_tables() {
    let manifest = "[package]\nname = \"x\"\n\n[dependencies]\njson = { path = \"../json\" }\n# note\n\n[dev-dependencies]\nserde = \"1\"\n\n[lints]\nworkspace = true\n";
    let lines = dependency_lines(manifest);
    assert_eq!(
        lines,
        vec!["json = { path = \"../json\" }", "serde = \"1\""]
    );
    assert_eq!(dependency_name(lines[0]), "json");
}

#[test]
fn a_lock_names_the_sources_of_crates_from_elsewhere() {
    let lock = "[[package]]\nname = \"a\"\n\n[[package]]\nname = \"b\"\nsource = \"git+https://x.test/b\"\n";
    assert_eq!(
        locked_sources(lock),
        vec!["source = \"git+https://x.test/b\""]
    );
}

#[test]
fn the_dependencies_a_workspace_shares_are_read_apart_from_its_own() {
    let manifest = "[workspace.dependencies]\nsdk = { git = \"https://x.test/core\", tag = \"v1.0.0\" }\n\n[workspace.lints.rust]\nunsafe_code = \"warn\"\n\n[dependencies]\nsdk = { workspace = true }\n";
    assert_eq!(
        dependency_lines(manifest),
        vec!["sdk = { workspace = true }"]
    );
    let lines = shared_dependency_lines(manifest);
    assert_eq!(
        lines,
        vec!["sdk = { git = \"https://x.test/core\", tag = \"v1.0.0\" }"]
    );
}

#[test]
fn a_dependency_taken_from_the_workspace_is_named_by_its_crate() {
    assert_eq!(dependency_name("sdk = { workspace = true }"), "sdk");
    assert_eq!(dependency_name("sdk.workspace = true"), "sdk");
}
