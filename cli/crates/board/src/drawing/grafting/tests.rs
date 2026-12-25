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
fn only_added_lines_and_names_are_what_is_left() {
    let diff = format!(
        "{}diff --git a/api/b.ts b/api/b.ts\n--- a/api/b.ts\n+++ b/api/b.ts\n@@ -1,2 +1,2 @@\n-{SWITCH}\n {SWITCH}\n+HTMLElement.prototype\ndiff --git a/api/c.ts b/api/c.ts\n@@ -1 +1,2 @@\n+one {SWITCH}\n+two {SWITCH}\n",
        adds(&format!("api/{SWITCH}/api.ts"))
    );
    let found = left(&diff, SWITCH);
    assert_eq!(
        found,
        [format!("api/{SWITCH}/api.ts"), "api/c.ts".to_string()]
    );
    assert!(left("", SWITCH).is_empty());
    let many: Vec<String> = (0..7).map(|at| at.to_string()).collect();
    assert_eq!(listed(&many), "0, 1, 2, 3, 4 (+2)");
}
