use super::{Rewound, rewind, since, snapshot};
use crate::testing::{Scratch, programs, repository};
use std::collections::HashSet;

#[test]
fn a_rewind_lists_what_changed_and_puts_every_file_back_as_it_was() {
    let folder = Scratch::new("rewind");
    let (programs, path) = (programs(), folder.0.as_path());
    repository(path);
    folder.write("a.ts", "one\nhalf\n");
    let tree = snapshot(&programs, path, "r1").unwrap();
    folder.write("a.ts", "two\nthree\n");
    folder.write("b.ts", "new\n");
    let file = |path: &str, status: &str, added, removed| Rewound {
        path: path.to_string(),
        status: status.to_string(),
        added,
        removed,
    };
    let listed = since(&programs, path, (&tree, "r2")).unwrap();
    assert_eq!(listed, [file("a.ts", "M", 2, 2), file("b.ts", "A", 1, 0)]);
    rewind(&programs, path, ((&tree, "r3"), &HashSet::new())).unwrap();
    assert_eq!(folder.read("a.ts"), "one\nhalf\n");
    assert!(!folder.0.join("b.ts").exists());
    assert!(since(&programs, path, (&tree, "r4")).unwrap().is_empty());
    let staged = programs.run(&["git", "diff", "--cached", "--name-only"], path);
    assert_eq!(staged.out, "");
}
