use super::*;
use crate::files::whole;
use crate::testing::Folder;
use std::os::unix::fs::symlink;

#[test]
fn a_link_standing_where_the_file_was_is_never_opened_through() {
    let folder = Folder::new("held-link");
    let outside = Folder::new("held-link-outside");
    fs::write(outside.join("kept"), "kept").unwrap();
    symlink(outside.join("kept"), folder.join("alias")).unwrap();
    symlink(outside.join("made"), folder.join("dangling")).unwrap();
    assert!(whole::put(Path::new(&folder.join("alias")), false, b"new").is_err());
    assert!(whole::extend(Path::new(&folder.join("alias")), false, "new").is_err());
    assert!(whole::put(Path::new(&folder.join("dangling")), false, b"new").is_err());
    assert!(whole::extend(Path::new(&folder.join("dangling")), false, "new").is_err());
    assert_eq!(fs::read_to_string(outside.join("kept")).unwrap(), "kept");
    assert!(!Path::new(&outside.join("made")).exists());
}

#[test]
fn a_file_is_opened_at_the_real_place_of_its_folder() {
    let folder = Folder::new("held-folder");
    let outside = Folder::new("held-folder-outside");
    symlink(outside.text(), folder.join("link")).unwrap();
    whole::put(Path::new(&folder.join("link/a.txt")), false, b"longer text").unwrap();
    whole::put(Path::new(&folder.join("link/a.txt")), false, b"short").unwrap();
    whole::extend(Path::new(&folder.join("link/a.txt")), false, " and more").unwrap();
    let read = fs::read_to_string(outside.join("a.txt")).unwrap();
    assert_eq!(read, "short and more");
}

#[test]
fn a_path_that_names_no_file_or_whose_folder_is_missing_is_an_error() {
    let folder = Folder::new("held-missing");
    assert!(open(Path::new("/"), false, OpenOptions::new().read(true)).is_err());
    let lost = folder.join("no/such/a.txt");
    assert!(whole::put(Path::new(&lost), false, b"x").is_err());
}

#[test]
fn a_judged_path_whose_folder_became_a_link_is_refused_and_nothing_is_made_anywhere() {
    let folder = Folder::new("held-judged");
    let outside = Folder::new("held-judged-outside");
    let root = fs::canonicalize(folder.text()).unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    let judged = root.join("docs/a.md");
    whole::put(&judged, true, b"first").unwrap();
    fs::rename(root.join("docs"), root.join("docs-kept")).unwrap();
    symlink(outside.text(), root.join("docs")).unwrap();
    let refused = whole::put(&judged, true, b"second").unwrap_err();
    assert!(
        refused.to_string().contains("replaced by a link"),
        "{refused}"
    );
    assert!(whole::extend(&judged, true, "second").is_err());
    assert!(!Path::new(&outside.join("a.md")).exists());
    let kept = fs::read_to_string(root.join("docs-kept/a.md")).unwrap();
    assert_eq!(kept, "first");
    whole::put(&judged, false, b"followed").unwrap();
    assert!(Path::new(&outside.join("a.md")).exists());
}

#[test]
fn a_file_made_by_an_open_that_is_then_refused_is_removed_again() {
    let folder = Folder::new("held-discard");
    let root = fs::canonicalize(folder.text()).unwrap();
    let place = root.join("made.txt");
    let (file, made) = entered(&place, OpenOptions::new().write(true)).unwrap();
    assert!(made);
    let other = root.join("other.txt");
    fs::write(&other, "kept").unwrap();
    discard(&file, &[other.clone(), place.clone()]);
    assert!(!place.exists());
    assert_eq!(fs::read_to_string(&other).unwrap(), "kept");
    fs::write(&place, "there").unwrap();
    let (_, made) = entered(&place, OpenOptions::new().write(true)).unwrap();
    assert!(!made);
}
