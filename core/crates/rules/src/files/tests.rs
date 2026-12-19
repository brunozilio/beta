use super::{packages_in, read, relative, sources, with_extension};
use crate::root;
use std::path::Path;

#[test]
fn sources_are_found_in_every_folder_below() {
    let found = sources(&root().join("core/crates/rules"));
    assert!(
        found
            .iter()
            .any(|path| path.ends_with("src/files/tests.rs"))
    );
    assert!(
        found
            .iter()
            .all(|path| path.extension().is_some_and(|e| e == "rs"))
    );
}

#[test]
fn files_are_found_by_their_extension() {
    let found = with_extension(&root().join("core/crates/rules"), "toml");
    assert_eq!(found, vec![root().join("core/crates/rules/Cargo.toml")]);
}

#[test]
fn packages_are_the_folders_that_hold_a_manifest() {
    let found = packages_in(&root().join("core/crates"));
    assert!(found.contains(&"rules".to_string()));
    assert!(found.contains(&"sdk".to_string()));
}

#[test]
fn a_missing_file_reads_as_empty_text() {
    assert_eq!(read(Path::new("/no/such/file")), "");
}

#[test]
fn a_path_is_named_from_the_root() {
    let path = root().join("core/crates/rules/src/lib.rs");
    assert_eq!(relative(&root(), &path), "core/crates/rules/src/lib.rs");
}

#[test]
fn the_entries_of_a_folder_come_sorted() {
    let found = super::entries(&root().join("core/crates/rules"));
    assert_eq!(
        found,
        vec![
            root().join("core/crates/rules/Cargo.toml"),
            root().join("core/crates/rules/src"),
            root().join("core/crates/rules/tests"),
        ]
    );
}
