use super::{Git, hex, quoted};
use sdk::ports::Files;
use testkit::Memory;

#[test]
fn a_quoted_word_cannot_end_its_quotes() {
    assert_eq!(quoted("a b"), "'a b'");
    assert_eq!(quoted("it's"), "'it'\\''s'");
    assert!(hex("1a2B3c") && !hex("1a2;") && !hex(""));
}

#[test]
fn a_folder_that_is_gone_falls_back_to_the_nearest_one_that_exists() {
    let disk = Memory::default();
    disk.write("/w/repo", "").unwrap();
    let git = Git {
        shell: &disk,
        files: &disk,
        root: "/w",
    };
    assert_eq!(git.folder("/w/repo/.agents/worktrees/gone"), "/w/repo");
    assert_eq!(git.folder("repo"), "/w/repo");
    assert_eq!(git.folder(""), "/w");
}
