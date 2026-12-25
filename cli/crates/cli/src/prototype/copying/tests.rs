use super::super::testing::apart;
use super::*;
use std::path::PathBuf;

pub fn folder(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!("copying-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(&at).unwrap();
    at.canonicalize().unwrap()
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
    copied(&tree, &copy).unwrap();
    assert_eq!(fs::read_to_string(copy.join("src/App.jsx")).unwrap(), "app");
    assert!(!copy.join(".env").exists() && !copy.join(".git").exists());
    let link = fs::read_link(copy.join("hosts")).unwrap();
    assert_eq!(link, Path::new("/etc/hosts"));
    assert!(copied(&tree, &copy).is_err());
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
    let why = copied(&tree, &at.join("copy/shop")).unwrap_err();
    assert!(why.contains("link"), "{why}");
    assert!(!at.join("real/shop").exists());
    let _ = fs::remove_dir_all(at);
}
