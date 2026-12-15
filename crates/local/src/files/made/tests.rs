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
    assert!(step(&root.join("docs")).is_err());
    assert!(fs::read_dir(outside.text()).unwrap().next().is_none());
}

#[test]
fn a_folder_that_is_a_file_or_cannot_be_made_is_an_error() {
    let folder = Folder::new("made-file");
    let root = root(&folder);
    fs::write(root.join("taken"), "x").unwrap();
    assert!(folders(&root.join("taken/a"), true).is_err());
    assert!(step(&root.join("taken")).is_err());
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
fn a_new_folder_is_made_under_a_hidden_random_name_and_moved_into_place() {
    let folder = Folder::new("made-hidden");
    let root = root(&folder);
    let (first, second) = (fresh(&root).unwrap(), fresh(&root).unwrap());
    assert_ne!(first, second);
    for temp in [&first, &second] {
        let name = temp.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with('.') && name.ends_with(".tmp"), "{name}");
        assert_eq!(temp.parent(), Some(root.as_path()));
    }
    settle(&first, &root.join("a")).unwrap();
    settle(&second, &root.join("b")).unwrap();
    assert_eq!(names(&root), ["a", "b"]);
    folders(&root.join("c/d"), true).unwrap();
    assert_eq!(names(&root), ["a", "b", "c"]);
    assert_eq!(names(&root.join("c")), ["d"]);
}

#[test]
fn a_folder_made_through_a_link_swapped_in_never_carries_the_wanted_name_and_is_removed() {
    let folder = Folder::new("made-swapped");
    let outside = Folder::new("made-swapped-outside");
    let root = root(&folder);
    symlink(outside.text(), root.join("docs")).unwrap();
    let refused = fresh(&root.join("docs")).unwrap_err();
    assert!(
        refused.to_string().contains("replaced by a link"),
        "{refused}"
    );
    assert!(step(&root.join("docs/wanted")).is_err());
    assert!(names(Path::new(&outside.text())).is_empty());
}

#[test]
fn a_link_put_at_the_name_meanwhile_is_not_followed_and_the_hidden_folder_is_removed() {
    let folder = Folder::new("made-planted");
    let outside = Folder::new("made-planted-outside");
    let root = root(&folder);
    let temp = fresh(&root).unwrap();
    symlink(outside.text(), root.join("a")).unwrap();
    let refused = settle(&temp, &root.join("a")).unwrap_err();
    assert!(
        refused.to_string().contains("replaced by a link"),
        "{refused}"
    );
    assert_eq!(names(&root), ["a"]);
    assert!(names(Path::new(&outside.text())).is_empty());
    let dangling = fresh(&root).unwrap();
    symlink(outside.join("later"), root.join("b")).unwrap();
    assert!(settle(&dangling, &root.join("b")).is_err());
    assert_eq!(names(&root), ["a", "b"]);
    assert!(names(Path::new(&outside.text())).is_empty());
}

#[test]
fn a_folder_someone_else_made_meanwhile_is_kept_with_what_it_holds() {
    let folder = Folder::new("made-twice");
    let root = root(&folder);
    let temp = fresh(&root).unwrap();
    fs::create_dir(root.join("a")).unwrap();
    fs::write(root.join("a/kept.md"), "kept").unwrap();
    settle(&temp, &root.join("a")).unwrap();
    assert_eq!(names(&root), ["a"]);
    assert_eq!(fs::read_to_string(root.join("a/kept.md")).unwrap(), "kept");
    let empty = fresh(&root).unwrap();
    fs::create_dir(root.join("b")).unwrap();
    settle(&empty, &root.join("b")).unwrap();
    assert_eq!(names(&root), ["a", "b"]);
}
