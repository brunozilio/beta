use super::{Place, shown};
use crate::testing::{Folder, task};

#[test]
fn a_task_sends_its_files_and_its_repository_and_leaves_out_what_git_ignores() {
    let folder = Folder::new("listed");
    let root = task(&folder);
    folder.write("task/repo/target/big", "x");
    folder.write("task/repo/new.txt", "new");
    folder.write("task/notes.txt", "loose");
    folder.write("repo/.git/hooks/post-commit", "#!/bin/sh");
    let place = Place::of(&root, Vec::new());
    let listed = place.listed().unwrap();
    let has = |name: &str| listed.contains_key(&shown(&folder.0.join(name)));
    for name in [
        "task/repo/a.txt",
        "task/repo/new.txt",
        "task/repo/.git",
        "task/notes.txt",
        "repo/.git/HEAD",
        "repo/.git/worktrees/repo/HEAD",
    ] {
        assert!(has(name), "{name}");
    }
    for name in [
        "task/repo/target/big",
        "repo/a.txt",
        "repo/.git/hooks/post-commit",
    ] {
        assert!(!has(name), "{name}");
    }
    assert_eq!(place.folders().len(), 2);
}
