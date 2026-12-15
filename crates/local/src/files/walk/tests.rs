use super::*;
use crate::testing::Folder;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn linked() -> io::Error {
    io::Error::other("a link stands on the way")
}

fn root(folder: &Folder) -> PathBuf {
    std::fs::canonicalize(folder.text()).unwrap()
}

fn names(held: &OwnedFd) -> Vec<String> {
    let listed = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let opened = fs::openat(held, ".", listed, Mode::empty()).unwrap();
    let mut names: Vec<String> = fs::Dir::read_from(&opened)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != "." && name != "..")
        .collect();
    names.sort();
    names
}

#[test]
fn a_real_folder_is_held_one_name_at_a_time_from_the_root() {
    let folder = Folder::new("walk-held");
    let root = root(&folder);
    std::fs::create_dir_all(root.join("a/b")).unwrap();
    std::fs::write(root.join("a/b/kept.md"), "kept").unwrap();
    let held = real(&root.join("a/b"), false, linked).unwrap();
    std::fs::rename(root.join("a"), root.join("moved")).unwrap();
    let inside = fs::openat(&held, "kept.md", OFlags::RDONLY, Mode::empty());
    assert!(inside.is_ok());
    assert!(real(&root.join("a/b"), false, linked).is_err());
    assert!(real(&root.join("moved/b"), false, linked).is_ok());
}

#[test]
fn a_link_at_any_name_is_refused_as_a_link_and_a_file_as_what_it_is() {
    let folder = Folder::new("walk-linked");
    let outside = Folder::new("walk-linked-outside");
    let root = root(&folder);
    std::fs::create_dir_all(root.join("a/b")).unwrap();
    symlink(outside.text(), root.join("a/link")).unwrap();
    symlink(outside.join("later"), root.join("a/dangling")).unwrap();
    std::fs::write(root.join("a/file"), "x").unwrap();
    for name in ["a/link", "a/link/deeper", "a/dangling", "a/dangling/deeper"] {
        for make in [false, true] {
            let refused = real(&root.join(name), make, linked).unwrap_err();
            assert_eq!(refused.to_string(), "a link stands on the way", "{name}");
        }
    }
    let file = real(&root.join("a/file/deeper"), true, linked).unwrap_err();
    assert_ne!(file.to_string(), "a link stands on the way");
    let missing = real(&root.join("a/none/deeper"), false, linked).unwrap_err();
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
    assert!(std::fs::read_dir(outside.text()).unwrap().next().is_none());
}

#[test]
fn missing_folders_are_made_inside_the_folder_held_and_nowhere_else() {
    let folder = Folder::new("walk-made");
    let root = root(&folder);
    let held = real(&root.join("a/b"), true, linked).unwrap();
    std::fs::write(root.join("a/b/seen.md"), "x").unwrap();
    assert_eq!(names(&held), ["seen.md"]);
    let again = real(&root.join("a/b"), true, linked).unwrap();
    assert_eq!(names(&again), ["seen.md"]);
    let above = real(&root.join("a"), false, linked).unwrap();
    assert_eq!(names(&above), ["b"]);
}

#[test]
fn a_path_that_is_not_whole_is_not_walked() {
    assert!(real(Path::new("relative/folder"), true, linked).is_err());
    assert!(real(Path::new("/tmp/../etc"), false, linked).is_err());
    assert!(!Path::new("relative").exists());
    assert!(real(Path::new("/"), false, linked).is_ok());
}

#[test]
fn a_folder_nobody_judged_is_held_through_its_links() {
    let folder = Folder::new("walk-followed");
    let outside = Folder::new("walk-followed-outside");
    symlink(outside.text(), folder.join("link")).unwrap();
    let held = followed(Path::new(&folder.join("link"))).unwrap();
    assert!(!link(&held, OsStr::new("a.md")));
    symlink("elsewhere", outside.join("a.md")).unwrap();
    assert!(link(&held, OsStr::new("a.md")));
    assert!(followed(Path::new(&folder.join("missing"))).is_err());
}
