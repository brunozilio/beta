use super::unresolved;
use crate::git::git;
use crate::testing::{Scratch, programs, repository};

#[test]
fn a_merge_left_with_conflicts_or_their_marks_is_not_resolved() {
    let folder = Scratch::new("unresolved");
    let path = folder.0.join("repo");
    repository(&path);
    let run = |line: &[&str]| git(&programs(), &path, line);
    run(&["switch", "--quiet", "-c", "other"]).unwrap();
    folder.write("repo/a.ts", "theirs\n");
    run(&["commit", "--quiet", "-am", "theirs"]).unwrap();
    run(&["switch", "--quiet", "main"]).unwrap();
    folder.write("repo/a.ts", "ours\n");
    assert!(!unresolved(&programs(), &path));
    run(&["commit", "--quiet", "-am", "ours"]).unwrap();
    assert!(run(&["merge", "other"]).is_err());
    assert!(unresolved(&programs(), &path));
    run(&["add", "a.ts"]).unwrap();
    assert!(unresolved(&programs(), &path));
    folder.write("repo/a.ts", "ours and theirs\n");
    run(&["add", "a.ts"]).unwrap();
    assert!(!unresolved(&programs(), &path));
}
