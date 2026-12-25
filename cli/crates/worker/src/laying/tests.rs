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

#[test]
fn a_prototype_leaves_out_what_its_own_gitignore_names() {
    let folder = Folder::new("prototype");
    let root = task(&folder);
    folder.write("task/.agents/plans/a.md", "plan");
    folder.write("task/.agents/prototype/.gitignore", "node_modules/\n");
    folder.write("task/.agents/prototype/a.txt", "one");
    folder.write("task/.agents/prototype/src/new.js", "new");
    folder.write("task/.agents/prototype/node_modules/x/index.js", "big");
    let listed = Place::of(&root, Vec::new()).listed().unwrap();
    let has = |name: &str| listed.contains_key(&shown(&root.join(".agents").join(name)));
    assert!(has("plans/a.md") && has("prototype/.gitignore"));
    assert!(has("prototype/a.txt") && has("prototype/src/new.js"));
    assert!(!has("prototype/node_modules/x/index.js"));
}
