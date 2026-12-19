use super::*;
use crate::testing::Folder;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn root(folder: &Folder) -> PathBuf {
    std::fs::canonicalize(folder.text()).unwrap()
}

fn shown(base: &Path, judged: bool) -> Vec<(String, bool)> {
    let found = entries(base, judged).unwrap();
    let named = |each: Entry| {
        let inside = Path::new(&each.path).strip_prefix(base).unwrap();
        (inside.to_string_lossy().into_owned(), each.folder)
    };
    found.into_iter().map(named).collect()
}

#[test]
fn a_judged_folder_lists_the_same_entries_as_one_nobody_judged() {
    let folder = Folder::new("listed-same");
    let outside = Folder::new("listed-same-outside");
    let root = root(&folder);
    std::fs::create_dir(root.join("docs")).unwrap();
    std::fs::write(root.join("b.md"), "b").unwrap();
    std::fs::write(root.join("a.md"), "a").unwrap();
    symlink(outside.text(), root.join("pointer")).unwrap();
    symlink(root.join("missing"), root.join("dangling")).unwrap();
    let wanted = [
        ("a.md".to_string(), false),
        ("b.md".to_string(), false),
        ("dangling".to_string(), false),
        ("docs".to_string(), true),
        ("pointer".to_string(), true),
    ];
    assert_eq!(shown(&root, true), wanted);
    assert_eq!(shown(&root, false), wanted);
    assert!(shown(&root.join("docs"), true).is_empty());
}

#[test]
fn a_judged_folder_that_became_a_link_is_not_listed_through() {
    let folder = Folder::new("listed-link");
    let outside = Folder::new("listed-link-outside");
    let root = root(&folder);
    std::fs::write(outside.join("secret.md"), "x").unwrap();
    symlink(outside.text(), root.join("docs")).unwrap();
    let refused = entries(&root.join("docs"), true).err().unwrap();
    assert!(refused.to_string().contains("replaced by a link"));
    assert!(refused.to_string().contains("nothing was listed"));
    assert_eq!(
        shown(&root.join("docs"), false),
        [("secret.md".to_string(), false)]
    );
}

#[test]
fn a_link_on_the_way_to_a_judged_folder_is_not_listed_through() {
    let folder = Folder::new("listed-way");
    let outside = Folder::new("listed-way-outside");
    let root = root(&folder);
    std::fs::create_dir(outside.join("b")).unwrap();
    std::fs::write(outside.join("b/secret.md"), "x").unwrap();
    symlink(outside.text(), root.join("a")).unwrap();
    let refused = entries(&root.join("a/b"), true).err().unwrap();
    assert!(refused.to_string().contains("replaced by a link"));
    assert_eq!(shown(&root.join("a/b"), false).len(), 1);
}

#[test]
fn a_judged_path_that_is_a_file_or_missing_is_an_error_that_names_no_link() {
    let folder = Folder::new("listed-file");
    let root = root(&folder);
    std::fs::write(root.join("a.md"), "a").unwrap();
    for name in ["a.md", "missing", "relative/../a.md"] {
        let refused = entries(&root.join(name), true).err().unwrap();
        assert!(!refused.to_string().contains("replaced by a link"));
    }
    assert!(entries(Path::new("docs"), true).is_err());
}
