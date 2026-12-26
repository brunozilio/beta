use super::super::testing::apart;
use super::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

pub fn folder(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!("copying-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(&at).unwrap();
    at.canonicalize().unwrap()
}

fn whole(tree: &Path, copy: &Path) -> Result<(), String> {
    let names = worker::laying::tracked(tree)?;
    copied(&names, (tree, copy), &Skips::default())
}

fn git(at: &Path, words: &[&str]) {
    let ran = apart("git").args(words).current_dir(at).output();
    assert!(ran.unwrap().status.success(), "{words:?}");
}

#[test]
fn the_copy_leaves_out_what_git_ignores_and_keeps_links_as_links() {
    let at = folder("whole");
    let tree = at.join("shop");
    fs::create_dir_all(tree.join("src")).unwrap();
    git(&tree, &["init", "-q"]);
    fs::write(tree.join(".gitignore"), ".env\n").unwrap();
    fs::write(tree.join(".env"), "TOKEN=1").unwrap();
    fs::write(tree.join("src/App.jsx"), "app").unwrap();
    symlink("/etc/hosts", tree.join("hosts")).unwrap();
    let copy = at.join("copy/shop");
    whole(&tree, &copy).unwrap();
    assert_eq!(fs::read_to_string(copy.join("src/App.jsx")).unwrap(), "app");
    assert!(!copy.join(".env").exists() && !copy.join(".git").exists());
    let link = fs::read_link(copy.join("hosts")).unwrap();
    assert_eq!(link, Path::new("/etc/hosts"));
    assert!(whole(&tree, &copy).is_err());
    let _ = fs::remove_dir_all(at);
}

#[test]
fn a_copy_is_never_made_through_a_link() {
    let at = folder("linked");
    let tree = at.join("shop");
    fs::create_dir_all(&tree).unwrap();
    git(&tree, &["init", "-q"]);
    fs::create_dir(at.join("real")).unwrap();
    symlink(at.join("real"), at.join("copy")).unwrap();
    let why = whole(&tree, &at.join("copy/shop")).unwrap_err();
    assert!(why.contains("cannot copy"), "{why}");
    assert!(!at.join("real/shop").exists());
    let _ = fs::remove_dir_all(at);
}

fn replaced(tree: &Path, name: &str, lands: &Path) {
    fs::create_dir(tree.join(name)).unwrap();
    fs::write(tree.join(name).join("keys"), "own").unwrap();
    git(tree, &["add", "-f", &format!("{name}/keys")]);
    fs::remove_dir_all(tree.join(name)).unwrap();
    symlink(lands, tree.join(name)).unwrap();
}

#[test]
fn a_folder_replaced_by_a_link_is_neither_read_nor_written_through() {
    let at = folder("swapped");
    let tree = at.join("shop");
    for each in ["shop", "sw", "copy/sw", "out"] {
        fs::create_dir_all(at.join(each)).unwrap();
    }
    git(&tree, &["init", "-q"]);
    fs::write(at.join("sw/keys"), "secret").unwrap();
    fs::write(at.join("out/keys"), "secret").unwrap();
    replaced(&tree, "a", Path::new("../sw"));
    replaced(&tree, "b", &at.join("out"));
    replaced(&tree, "hidden", Path::new("../sw"));
    fs::write(tree.join(".gitignore"), "hidden\n").unwrap();
    let copy = at.join("copy/shop");
    whole(&tree, &copy).unwrap();
    assert!(!at.join("copy/sw/keys").exists());
    assert_eq!(fs::read_to_string(at.join("out/keys")).unwrap(), "secret");
    assert!(!copy.join("hidden").exists());
    assert_eq!(fs::read_link(copy.join("a")).unwrap(), Path::new("../sw"));
    assert_eq!(fs::read_link(copy.join("b")).unwrap(), at.join("out"));
    let _ = fs::remove_dir_all(at);
}
