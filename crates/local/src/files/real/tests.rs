use super::*;
use crate::testing::Folder;
use std::os::unix::fs::symlink;

fn text(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn dot_dot_after_a_missing_folder_climbs_instead_of_vanishing() {
    let folder = Folder::new("real-climb");
    let root = text(real(Path::new(&folder.text())));
    fs::create_dir_all(folder.join("src")).unwrap();
    let asked = folder.join("worktrees/t1/zz/../../../src/main.rs");
    assert_eq!(text(real(Path::new(&asked))), format!("{root}/src/main.rs"));
    let escaped = folder.join("zz/../../outside.txt");
    let landed = text(real(Path::new(&escaped)));
    assert!(!landed.starts_with(&format!("{root}/")), "{landed}");
    assert!(landed.ends_with("/outside.txt"));
}

#[test]
fn dots_are_resolved_as_text_and_never_climb_above_the_top() {
    assert_eq!(lexical(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
    assert_eq!(lexical(Path::new("/../../etc")), PathBuf::from("/etc"));
    assert_eq!(lexical(Path::new("a/../../b")), PathBuf::from("../b"));
}

#[test]
fn a_dangling_link_resolves_to_where_a_write_would_land() {
    let folder = Folder::new("real-dangling");
    let outside = Folder::new("real-dangling-outside");
    let away = text(real(Path::new(&outside.text())));
    symlink(outside.join("made.txt"), folder.join("notes.md")).unwrap();
    assert_eq!(
        text(real(Path::new(&folder.join("notes.md")))),
        format!("{away}/made.txt")
    );
    assert_eq!(
        link(Path::new(&folder.join("notes.md"))).map(text),
        Some(format!("{away}/made.txt"))
    );
}

#[test]
fn a_dangling_relative_link_is_followed_from_the_real_folder_of_the_link() {
    let folder = Folder::new("real-relative");
    let root = text(real(Path::new(&folder.text())));
    fs::create_dir_all(folder.join("docs/deep")).unwrap();
    symlink("../../../escaped.txt", folder.join("docs/deep/notes.md")).unwrap();
    let landed = text(real(Path::new(&folder.join("docs/deep/notes.md"))));
    let above = Path::new(&root).parent().unwrap().join("escaped.txt");
    assert_eq!(landed, text(above));
}

#[test]
fn a_link_inside_the_target_of_a_dangling_link_is_followed_before_its_dot_dot() {
    let folder = Folder::new("real-chained");
    let outside = Folder::new("real-chained-outside");
    let away = text(real(Path::new(&outside.text())));
    fs::create_dir_all(outside.join("deep")).unwrap();
    symlink(outside.join("deep"), folder.join("b")).unwrap();
    symlink("b/../made.txt", folder.join("a")).unwrap();
    assert_eq!(
        text(real(Path::new(&folder.join("a")))),
        format!("{away}/made.txt")
    );
}

#[test]
fn a_link_that_points_at_itself_ends_instead_of_looping() {
    let folder = Folder::new("real-loop");
    symlink("loop", folder.join("loop")).unwrap();
    let landed = text(real(Path::new(&folder.join("loop/x.txt"))));
    assert!(landed.ends_with("/loop/x.txt"), "{landed}");
}

#[test]
fn a_plain_file_is_no_link() {
    let folder = Folder::new("real-plain");
    fs::write(folder.join("a.txt"), "x").unwrap();
    assert_eq!(link(Path::new(&folder.join("a.txt"))), None);
    assert_eq!(link(Path::new(&folder.join("missing.txt"))), None);
}
