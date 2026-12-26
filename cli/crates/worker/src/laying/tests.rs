use super::{Place, shown};
use crate::testing::{Folder, git, task};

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

#[test]
fn a_prototype_takes_along_what_git_tracks_though_ignored_and_nothing_through_a_link() {
    let folder = Folder::new("forced");
    let root = task(&folder);
    let copy = "task/.agents/prototype/repo";
    folder.write("task/repo/src/app.js", "app");
    folder.write("task/repo/lib/key.js", "key");
    git(&root.join("repo"), &["add", "src/app.js", "lib/key.js"]);
    folder.write(&format!("{copy}/.gitignore"), "*.js\n");
    folder.write(&format!("{copy}/src/app.js"), "app");
    folder.write(&format!("{copy}/src/built.js"), "built");
    folder.write("out/key.js", "secret");
    std::os::unix::fs::symlink(folder.0.join("out"), folder.0.join(copy).join("lib")).unwrap();
    let listed = Place::of(&root, Vec::new()).listed().unwrap();
    let has = |name: &str| listed.contains_key(&shown(&folder.0.join(copy).join(name)));
    assert!(has("src/app.js") && !has("src/built.js"));
    assert!(!has("lib/key.js"));
}
