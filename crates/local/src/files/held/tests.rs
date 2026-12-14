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
    assert!(whole::put(Path::new(&folder.join("alias")), b"new").is_err());
    assert!(whole::extend(Path::new(&folder.join("alias")), "new").is_err());
    assert!(whole::put(Path::new(&folder.join("dangling")), b"new").is_err());
    assert!(whole::extend(Path::new(&folder.join("dangling")), "new").is_err());
    assert_eq!(fs::read_to_string(outside.join("kept")).unwrap(), "kept");
    assert!(!Path::new(&outside.join("made")).exists());
}

#[test]
fn a_file_is_opened_at_the_real_place_of_its_folder() {
    let folder = Folder::new("held-folder");
    let outside = Folder::new("held-folder-outside");
    symlink(outside.text(), folder.join("link")).unwrap();
    whole::put(Path::new(&folder.join("link/a.txt")), b"longer text").unwrap();
    whole::put(Path::new(&folder.join("link/a.txt")), b"short").unwrap();
    whole::extend(Path::new(&folder.join("link/a.txt")), " and more").unwrap();
    let read = fs::read_to_string(outside.join("a.txt")).unwrap();
    assert_eq!(read, "short and more");
}

#[test]
fn a_path_that_names_no_file_or_whose_folder_is_missing_is_an_error() {
    let folder = Folder::new("held-missing");
    assert!(open(Path::new("/"), OpenOptions::new().read(true)).is_err());
    let lost = folder.join("no/such/a.txt");
    assert!(whole::put(Path::new(&lost), b"x").is_err());
}
