use super::{applied, left, listed};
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
        assert!(!applied(&programs(), &tree, &patch), "{path}");
        assert_eq!(folder.read("api/a.ts"), "one\n");
    }
    assert!(!folder.0.join("out/x").exists() && !tree.join(".git/hooks/x").exists());
    std::fs::write(&patch, format!("{begun}{}", adds("new/x"))).unwrap();
    assert!(applied(&programs(), &tree, &patch));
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
