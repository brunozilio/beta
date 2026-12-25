use super::*;
use crate::testing::Folder;
use std::io::{Read, Write};
use std::os::unix::fs::symlink;

fn root(folder: &Folder) -> PathBuf {
    std::fs::canonicalize(folder.text()).unwrap()
}

#[test]
fn nothing_is_read_or_written_below_a_link_and_a_link_is_told_apart() {
    let folder = Folder::new("beneath");
    let root = root(&folder);
    std::fs::create_dir_all(root.join("real")).unwrap();
    std::fs::write(root.join("real/a"), "one").unwrap();
    symlink(root.join("real"), root.join("way")).unwrap();
    assert!(matches!(
        found(&root.join("way/a")).unwrap(),
        Found::Nothing
    ));
    assert!(matches!(found(&root.join("way")).unwrap(), Found::Link(_)));
    assert!(matches!(found(&root.join("real")).unwrap(), Found::Nothing));
    assert!(matches!(
        found(&root.join("none/a")).unwrap(),
        Found::Nothing
    ));
    let Found::File(mut read) = found(&root.join("real/a")).unwrap() else {
        panic!("a plain file is read");
    };
    let mut text = String::new();
    read.read_to_string(&mut text).unwrap();
    assert_eq!(text, "one");
    assert!(file(&root.join("way/b"), false).is_err());
    assert!(file(&root.join("real/a"), false).is_err());
    let mut made = file(&root.join("new/deep/b"), true).unwrap();
    made.write_all(b"two").unwrap();
    assert_eq!(std::fs::read(root.join("new/deep/b")).unwrap(), b"two");
    assert!(link(&root.join("way/c"), Path::new("a")).is_err());
}

#[test]
fn a_folder_goes_whole_and_what_its_links_lead_to_stays() {
    let folder = Folder::new("beneath-gone");
    let root = root(&folder);
    std::fs::create_dir_all(root.join("copy/a/b")).unwrap();
    std::fs::create_dir_all(root.join("kept")).unwrap();
    std::fs::write(root.join("kept/x"), "x").unwrap();
    std::fs::write(root.join("copy/a/b/c"), "c").unwrap();
    symlink(root.join("kept"), root.join("copy/a/out")).unwrap();
    symlink(root.join("kept"), root.join("way")).unwrap();
    assert!(removed(&root.join("way/x")).is_err());
    removed(&root.join("copy")).unwrap();
    removed(&root.join("copy")).unwrap();
    assert!(!root.join("copy").exists() && root.join("kept/x").exists());
}
