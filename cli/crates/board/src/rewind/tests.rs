use super::{Rewound, rewind, since, snapshot};
use crate::testing::{Scratch, programs, repository};
use std::collections::HashSet;
use std::fs;

#[test]
fn a_rewind_lists_what_changed_and_puts_every_file_back_as_it_was() {
    let folder = Scratch::new("rewind");
    let (programs, path) = (programs(), folder.0.as_path());
    repository(path);
    folder.write("a.ts", "one\nhalf\n");
    let tree = snapshot(&programs, path).unwrap();
    folder.write("a.ts", "two\nthree\n");
    folder.write("b.ts", "new\n");
    let file = |path: &str, status: &str, added, removed| Rewound {
        path: path.to_string(),
        status: status.to_string(),
        added,
        removed,
    };
    let listed = since(&programs, path, &tree).unwrap();
    assert_eq!(listed, [file("a.ts", "M", 2, 2), file("b.ts", "A", 1, 0)]);
    rewind(&programs, path, ((&tree), &HashSet::new())).unwrap();
    assert_eq!(folder.read("a.ts"), "one\nhalf\n");
    assert!(!folder.0.join("b.ts").exists());
    assert!(since(&programs, path, &tree).unwrap().is_empty());
    let staged = programs.run(&["git", "diff", "--cached", "--name-only"], path);
    assert_eq!(staged.out, "");
}

#[test]
fn snapshots_taken_at_once_never_share_a_file_and_leave_none_behind() {
    let folder = Scratch::new("rewind-at-once");
    let repos = ["one", "two"].map(|name| folder.0.join(name));
    for (at, repo) in repos.iter().enumerate() {
        repository(repo);
        fs::write(repo.join("own.ts"), format!("{at}\n")).unwrap();
    }
    let alone = repos
        .each_ref()
        .map(|repo| snapshot(&programs(), repo).unwrap());
    assert_ne!(alone[0], alone[1]);
    std::thread::scope(|scope| {
        for at in (0..2).cycle().take(8) {
            let (repo, wanted) = (&repos[at], &alone[at]);
            scope.spawn(move || {
                for _ in 0..5 {
                    assert_eq!(snapshot(&programs(), repo).as_ref(), Ok(wanted));
                }
            });
        }
    });
}
