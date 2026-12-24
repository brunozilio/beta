use super::{joined, unresolved};
use crate::git::git;
use crate::testing::{Scratch, programs, repository};
use std::path::{Path, PathBuf};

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

const BRANCH: &str = "task/ship";

struct Sent {
    folder: Scratch,
    own: PathBuf,
    other: PathBuf,
}

fn at(path: &Path, line: &[&str]) -> String {
    git(&programs(), path, line).unwrap()
}

fn sent(name: &str) -> Sent {
    let folder = Scratch::new(name);
    let (repo, own) = (folder.0.join("repo"), folder.0.join("own"));
    let other = folder.0.join("other");
    repository(&repo);
    at(&repo, &["init", "--quiet", "--bare", "../origin.git"]);
    at(&repo, &["remote", "add", "origin", "../origin.git"]);
    let path = own.to_str().unwrap();
    at(&repo, &["worktree", "add", "--quiet", "-b", BRANCH, path]);
    at(&own, &["push", "--quiet", "origin", BRANCH]);
    at(
        &folder.0,
        &["clone", "--quiet", "-b", BRANCH, "origin.git", "other"],
    );
    Sent { folder, own, other }
}

impl Sent {
    fn commits(&self, place: &str, file: &str, text: &str) {
        let path = self.folder.0.join(place);
        self.folder.write(&format!("{place}/{file}"), text);
        at(&path, &["add", file]);
        at(&path, &["commit", "--quiet", "-m", text.trim()]);
    }

    fn pushes(&self) -> Result<String, String> {
        git(
            &programs(),
            &self.own,
            &["push", "--quiet", "origin", BRANCH],
        )
    }
}

#[test]
fn what_someone_else_sent_to_the_branch_is_taken_in_so_the_task_can_send_its_own() {
    let sent = sent("joined");
    sent.commits("other", "theirs.ts", "theirs\n");
    at(&sent.other, &["push", "--quiet", "origin", BRANCH]);
    sent.commits("own", "ours.ts", "ours\n");
    assert!(sent.pushes().is_err());
    joined(&programs(), &sent.own, BRANCH).unwrap();
    assert_eq!(sent.folder.read("own/theirs.ts"), "theirs\n");
    assert_eq!(sent.folder.read("own/ours.ts"), "ours\n");
    assert_eq!(at(&sent.own, &["status", "--porcelain"]), "");
    sent.pushes().unwrap();
}

#[test]
fn a_branch_that_holds_all_or_was_never_sent_is_left_as_it_is() {
    let sent = sent("joined-same");
    sent.commits("own", "ours.ts", "ours\n");
    let before = at(&sent.own, &["rev-parse", "HEAD"]);
    joined(&programs(), &sent.own, BRANCH).unwrap();
    joined(&programs(), &sent.own, "task/never-sent").unwrap();
    assert_eq!(at(&sent.own, &["rev-parse", "HEAD"]), before);
}

#[test]
fn a_change_that_meets_the_task_s_own_is_told_and_nothing_is_touched() {
    let sent = sent("joined-clash");
    sent.commits("other", "a.ts", "theirs\n");
    at(&sent.other, &["push", "--quiet", "origin", BRANCH]);
    sent.commits("own", "a.ts", "ours\n");
    let before = at(&sent.own, &["rev-parse", "HEAD"]);
    let why = joined(&programs(), &sent.own, BRANCH).unwrap_err();
    assert!(why.contains(BRANCH), "{why}");
    assert_eq!(sent.folder.read("own/a.ts"), "ours\n");
    assert_eq!(at(&sent.own, &["rev-parse", "HEAD"]), before);
    assert_eq!(at(&sent.own, &["status", "--porcelain"]), "");
}
