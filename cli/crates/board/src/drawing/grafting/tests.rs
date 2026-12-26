use super::{applied, given, left, listed};
use crate::testing::{Scratch, programs, repository};
use std::os::unix::fs::symlink;

const SWITCH: &str = "prototype_1a2b3c4d";

fn adds(path: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+new\n"
    )
}

#[test]
fn a_patch_never_goes_through_a_link_nor_out_of_the_worktree() {
    let folder = Scratch::new("grafting");
    let tree = folder.0.join("api");
    repository(&tree);
    std::fs::create_dir(folder.0.join("out")).unwrap();
    symlink(folder.0.join("out"), tree.join("sub")).unwrap();
    let patch = folder.0.join("p.diff");
    let begun = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1 @@\n-one\n+two\n";
    for path in ["sub/x", "../out/x", ".git/hooks/x"] {
        std::fs::write(&patch, format!("{begun}{}", adds(path))).unwrap();
        assert!(!applied(&programs(), &tree, (&patch, false)), "{path}");
        assert_eq!(folder.read("api/a.ts"), "one\n");
    }
    assert!(!folder.0.join("out/x").exists() && !tree.join(".git/hooks/x").exists());
    std::fs::write(&patch, format!("{begun}{}", adds("new/x"))).unwrap();
    assert!(applied(&programs(), &tree, (&patch, false)));
    assert_eq!(folder.read("api/a.ts"), "two\n");
    assert_eq!(folder.read("api/new/x"), "new\n");
}

#[test]
fn what_is_left_is_any_file_that_holds_or_bears_the_switch() {
    let folder = Scratch::new("leftover");
    let tree = folder.0.join("api");
    repository(&tree);
    let search = || left(&programs(), &tree, SWITCH);
    folder.write("api/b.js", "HTMLElement.prototype");
    folder.write("api/.gitignore", "out\n");
    folder.write("api/out/x.js", SWITCH);
    assert_eq!(search().unwrap(), [""; 0]);
    folder.write(&format!("api/{SWITCH}/mock.js"), "mock");
    folder.write("api/a.ts", SWITCH);
    let own = format!("{SWITCH}/mock.js");
    assert_eq!(search().unwrap(), ["a.ts", own.as_str()]);
    let many: Vec<String> = (0..7).map(|at| at.to_string()).collect();
    assert_eq!(listed(&many), "0, 1, 2, 3, 4 (+2)");
}

#[test]
fn a_search_that_could_not_be_made_is_not_clean() {
    let folder = Scratch::new("unread");
    let tree = folder.0.join("api");
    repository(&tree);
    folder.write("api/.git/index", "broken");
    assert!(left(&programs(), &tree, SWITCH).is_err());
    assert!(left(&programs(), &folder.0.join("none"), SWITCH).is_err());
}

#[test]
fn a_patch_tried_again_after_a_crash_never_lands_on_a_second_block_like_the_first() {
    let folder = Scratch::new("twice");
    let tree = folder.0.join("api");
    repository(&tree);
    let block = "a\nb\nc\ntwo\nd\ne\nf\n";
    folder.write("api/a.ts", &format!("top\n{block}{block}end\n"));
    let patch = folder.0.join("p.diff");
    let change = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -2,7 +2,7 @@ top\n a\n b\n c\n-two\n+new\n d\n e\n f\n";
    std::fs::write(&patch, change).unwrap();
    assert!(applied(&programs(), &tree, (&patch, true)));
    let once = folder.read("api/a.ts");
    assert_eq!(once.matches("new").count(), 1);
    assert!(applied(&programs(), &tree, (&patch, true)));
    assert_eq!(folder.read("api/a.ts"), once);
}

#[test]
fn a_patch_left_to_read_keeps_the_file_that_was_there() {
    let folder = Scratch::new("aside");
    let root = folder.0.canonicalize().unwrap();
    folder.write("p.diff", "new");
    folder.write(".agents/prototype.diff", "own");
    folder.write(".agents/prototype.1.diff", "first");
    given(&root, &root.join("p.diff")).unwrap();
    assert_eq!(folder.read(".agents/prototype.diff"), "new");
    assert_eq!(folder.read(".agents/prototype.1.diff"), "first");
    assert_eq!(folder.read(".agents/prototype.2.diff"), "own");
}
