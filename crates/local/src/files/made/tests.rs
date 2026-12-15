use super::*;
use crate::testing::Folder;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn root(folder: &Folder) -> PathBuf {
    fs::canonicalize(folder.text()).unwrap()
}

#[test]
fn missing_folders_of_a_judged_path_are_made_one_by_one_in_their_real_place() {
    let folder = Folder::new("made-plain");
    let root = root(&folder);
    folders(&root.join("a/b/c"), true).unwrap();
    assert!(root.join("a/b/c").is_dir());
    folders(&root.join("a/b/c"), true).unwrap();
    folders(&root.join("a/b/d"), true).unwrap();
    assert!(root.join("a/b/d").is_dir());
}

#[test]
fn a_judged_path_never_has_folders_made_through_a_link() {
    let folder = Folder::new("made-linked");
    let outside = Folder::new("made-linked-outside");
    let root = root(&folder);
    symlink(outside.text(), root.join("docs")).unwrap();
    let refused = folders(&root.join("docs/a/b"), true).unwrap_err();
    assert!(
        refused.to_string().contains("replaced by a link"),
        "{refused}"
    );
    symlink(outside.join("later"), root.join("dangling")).unwrap();
    assert!(folders(&root.join("dangling/a"), true).is_err());
    assert!(fs::read_dir(outside.text()).unwrap().next().is_none());
}

#[test]
fn a_folder_that_is_a_file_or_cannot_be_made_is_an_error() {
    let folder = Folder::new("made-file");
    let root = root(&folder);
    fs::write(root.join("taken"), "x").unwrap();
    assert!(folders(&root.join("taken/a"), true).is_err());
    assert_eq!(fs::read_to_string(root.join("taken")).unwrap(), "x");
}

#[test]
fn a_path_nobody_judged_still_has_its_folders_made_through_a_link() {
    let folder = Folder::new("made-free");
    let outside = Folder::new("made-free-outside");
    symlink(outside.text(), folder.join("docs")).unwrap();
    folders(Path::new(&folder.join("docs/a/b")), false).unwrap();
    assert!(Path::new(&outside.join("a/b")).is_dir());
}

fn names(folder: &Path) -> Vec<String> {
    let read = fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = read
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn only_the_wanted_folders_appear_and_one_already_there_keeps_what_it_holds() {
    let folder = Folder::new("made-names");
    let root = root(&folder);
    fs::create_dir(root.join("a")).unwrap();
    fs::write(root.join("a/kept.md"), "kept").unwrap();
    folders(&root.join("a/b/c"), true).unwrap();
    assert_eq!(names(&root), ["a"]);
    assert_eq!(names(&root.join("a")), ["b", "kept.md"]);
    assert_eq!(names(&root.join("a/b")), ["c"]);
    assert_eq!(fs::read_to_string(root.join("a/kept.md")).unwrap(), "kept");
}

#[test]
fn a_link_deep_among_the_folders_that_exist_gets_nothing_made_behind_it() {
    let folder = Folder::new("made-deep");
    let outside = Folder::new("made-deep-outside");
    let root = root(&folder);
    fs::create_dir_all(outside.join("there")).unwrap();
    fs::create_dir(root.join("a")).unwrap();
    symlink(outside.text(), root.join("a/link")).unwrap();
    let refused = folders(&root.join("a/link/there/new/er"), true).unwrap_err();
    assert!(
        refused.to_string().contains("replaced by a link"),
        "{refused}"
    );
    assert_eq!(names(Path::new(&outside.text())), ["there"]);
    assert!(names(Path::new(&outside.join("there"))).is_empty());
}
