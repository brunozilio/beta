use super::*;
use crate::files::whole;
use crate::testing::Folder;
use std::fs;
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
    assert!(write(Path::new("/"), false).is_err());
    assert!(read(Path::new("/")).is_err());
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
fn a_link_at_the_name_of_a_judged_file_is_not_followed_to_write_append_or_read() {
    let folder = Folder::new("held-last");
    let outside = Folder::new("held-last-outside");
    let root = fs::canonicalize(folder.text()).unwrap();
    fs::write(outside.join("kept"), "kept").unwrap();
    symlink(outside.join("kept"), root.join("alias")).unwrap();
    symlink(outside.join("made"), root.join("dangling")).unwrap();
    for name in ["alias", "dangling"] {
        assert!(write(&root.join(name), true).is_err());
        assert!(append(&root.join(name), true).is_err());
        let refused = read(&root.join(name)).unwrap_err();
        assert!(
            refused.to_string().contains("nothing was read"),
            "{refused}"
        );
    }
    assert_eq!(fs::read_to_string(outside.join("kept")).unwrap(), "kept");
    assert!(!Path::new(&outside.join("made")).exists());
}

#[test]
fn a_link_at_any_folder_of_a_judged_path_is_refused_however_deep_it_stands() {
    let folder = Folder::new("held-middle");
    let outside = Folder::new("held-middle-outside");
    let root = fs::canonicalize(folder.text()).unwrap();
    fs::create_dir_all(outside.join("b/c")).unwrap();
    fs::write(outside.join("b/c/a.md"), "outside secret").unwrap();
    fs::create_dir(root.join("a")).unwrap();
    symlink(outside.join("b"), root.join("a/b")).unwrap();
    let judged = root.join("a/b/c/a.md");
    let refused = read(&judged).unwrap_err();
    assert!(
        refused.to_string().contains("nothing was read"),
        "{refused}"
    );
    for refused in [write(&judged, true), append(&judged, true)] {
        let refused = refused.unwrap_err();
        assert!(
            refused.to_string().contains("replaced by a link"),
            "{refused}"
        );
    }
    assert!(parent(&root.join("a/b/c/new.md"), true).is_err());
    let kept = fs::read_to_string(outside.join("b/c/a.md")).unwrap();
    assert_eq!(kept, "outside secret");
    assert!(!Path::new(&outside.join("b/c/new.md")).exists());
}

#[test]
fn a_new_file_is_made_once_inside_the_held_folder_and_moved_or_removed_there() {
    let folder = Folder::new("held-fresh");
    let root = fs::canonicalize(folder.text()).unwrap();
    let wanted = root.join("grants.json");
    let (held, name) = parent(&wanted, true).unwrap();
    assert_eq!(name, "grants.json");
    drop(held.fresh(OsStr::new(".one.tmp")).unwrap());
    assert!(held.fresh(OsStr::new(".one.tmp")).is_err());
    held.rename(OsStr::new(".one.tmp"), name).unwrap();
    assert!(root.join("grants.json").is_file());
    assert!(!root.join(".one.tmp").exists());
    held.discard(name);
    assert!(!root.join("grants.json").exists());
}
