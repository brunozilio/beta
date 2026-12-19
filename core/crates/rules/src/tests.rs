use super::root;

#[test]
fn the_root_is_the_core_repository_that_holds_this_crate() {
    assert!(root().join("core/crates/rules/Cargo.toml").is_file());
    assert!(root().join("core/crates/sdk/Cargo.toml").is_file());
}
