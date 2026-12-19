use super::*;
use crate::testing::Folder;
use std::os::unix::fs::PermissionsExt;

fn names(folder: &Folder) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder.text())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_replaced_file_is_whole_private_and_leaves_no_temporary_file() {
    let folder = Folder::new("whole-replace");
    let path = folder.join("grants.json");
    fs::write(&path, "old").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    replace(Path::new(&path), false, b"new").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert_eq!(names(&folder), vec!["grants.json"]);
}

#[test]
fn a_failed_replace_keeps_the_old_content_and_cleans_up() {
    let folder = Folder::new("whole-failed");
    fs::create_dir_all(folder.join("taken/inner")).unwrap();
    assert!(replace(Path::new(&folder.join("taken")), false, b"new").is_err());
    assert_eq!(names(&folder), vec!["taken"]);
}

#[test]
fn replacing_a_linked_file_writes_its_target_and_keeps_the_link() {
    let folder = Folder::new("whole-linked");
    fs::write(folder.join("real.json"), "old").unwrap();
    std::os::unix::fs::symlink(folder.join("real.json"), folder.join("config.json")).unwrap();
    replace(Path::new(&folder.join("config.json")), false, b"new").unwrap();
    assert_eq!(fs::read_to_string(folder.join("real.json")).unwrap(), "new");
    let kept = fs::symlink_metadata(folder.join("config.json")).unwrap();
    assert!(kept.file_type().is_symlink());
}

#[test]
fn a_line_appended_after_a_torn_line_starts_on_its_own_line() {
    let folder = Folder::new("whole-torn");
    let path = folder.join("session.jsonl");
    fs::write(&path, "{\"a\":1}\n{\"b\":").unwrap();
    extend(Path::new(&path), false, "{\"c\":3}\n").unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"a\":1}\n{\"b\":\n{\"c\":3}\n"
    );
    extend(Path::new(&path), false, "{\"d\":4}\n").unwrap();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .ends_with("3}\n{\"d\":4}\n")
    );
}

#[test]
fn text_that_is_not_a_line_is_appended_as_it_is() {
    let folder = Folder::new("whole-plain");
    let path = folder.join("x.txt");
    extend(Path::new(&path), false, "one ").unwrap();
    extend(Path::new(&path), false, "two").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "one two");
}

#[test]
fn replacing_a_judged_file_never_goes_through_a_link_at_its_name_or_on_its_way() {
    let folder = Folder::new("whole-judged");
    let outside = Folder::new("whole-judged-outside");
    let root = fs::canonicalize(folder.text()).unwrap();
    fs::write(outside.join("real.json"), "old").unwrap();
    std::os::unix::fs::symlink(outside.join("real.json"), root.join("config.json")).unwrap();
    replace(&root.join("config.json"), true, b"new").unwrap();
    assert_eq!(
        fs::read_to_string(outside.join("real.json")).unwrap(),
        "old"
    );
    let landed = fs::symlink_metadata(root.join("config.json")).unwrap();
    assert!(landed.is_file());
    assert_eq!(fs::read_to_string(root.join("config.json")).unwrap(), "new");
    std::os::unix::fs::symlink(outside.text(), root.join("link")).unwrap();
    let refused = replace(&root.join("link/real.json"), true, b"through").unwrap_err();
    assert!(
        refused.to_string().contains("replaced by a link"),
        "{refused}"
    );
    assert_eq!(
        fs::read_to_string(outside.join("real.json")).unwrap(),
        "old"
    );
    assert_eq!(names(&outside), vec!["real.json"]);
    assert_eq!(names(&folder), vec!["config.json", "link"]);
}
