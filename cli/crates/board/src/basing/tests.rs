use super::since;
use crate::card::Card;
use crate::git::{self, counted, git};
use crate::lines::range;
use crate::tasks;
use crate::testing::{Scratch, parsed, programs, repository};
use std::path::PathBuf;

struct Bench {
    folder: Scratch,
    path: PathBuf,
    card: Card,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let folder = Scratch::new(name);
        let path = folder.0.join("repo");
        repository(&path);
        folder.write("repo/both.ts", "1\n2\n3\n");
        folder.write("repo/gone.ts", "old\n");
        let mut card = Card::blank("c", Vec::new());
        card.say("worktree", &path.to_string_lossy());
        let tree = r#"[{"name":"","path":"PATH","branch":"task","base":"main","pull":null}]"#;
        card.set(
            "trees",
            parsed(&tree.replace("PATH", &path.to_string_lossy())),
        );
        let bench = Bench { folder, path, card };
        bench.commit("base");
        bench.run(&["switch", "--quiet", "-c", "task"]);
        bench.folder.write("repo/both.ts", "1\ntask\n3\n");
        bench.folder.write("repo/own.ts", "own\n");
        bench.run(&["rm", "--quiet", "gone.ts"]);
        bench.commit("own");
        bench
    }

    fn run(&self, line: &[&str]) {
        git(&programs(), &self.path, line).unwrap();
    }

    fn commit(&self, words: &str) {
        self.run(&["add", "--all"]);
        self.run(&["commit", "--quiet", "-m", words]);
    }

    fn main_moves(&self) {
        self.run(&["switch", "--quiet", "main"]);
        self.folder.write("repo/a.ts", "main\n");
        self.folder.write("repo/theirs.ts", &"theirs\n".repeat(500));
        self.folder.write("repo/both.ts", "1\nmain\n3\n");
        self.folder.write("repo/gone.ts", "kept\n");
        self.commit("main moves");
        self.run(&["switch", "--quiet", "task"]);
    }

    fn diff(&self) -> String {
        git::changes(&programs(), &self.path, ("main", "api"))
    }

    fn merge(&self) {
        assert!(git(&programs(), &self.path, &["merge", "main"]).is_err());
    }

    fn resolved(&self) {
        self.folder.write("repo/both.ts", "1\nmain and task\n3\n");
        self.run(&["rm", "--quiet", "gone.ts"]);
        self.commit("merge");
    }
}

#[test]
fn only_the_task_s_own_changes_show_before_during_and_after_the_base_is_merged() {
    let bench = Bench::new("basing");
    let own = bench.diff();
    assert_eq!(counted(&own), (2, 2));
    bench.main_moves();
    assert_eq!(bench.diff(), own);
    bench.merge();
    let during = bench.diff();
    assert!(
        !during.contains("theirs.ts") && !during.contains("a/api/a.ts"),
        "{during}"
    );
    assert!(during.contains("b/api/own.ts"));
    assert!(during.contains("diff --git a/api/both.ts b/api/both.ts\nunmerged\n"));
    assert!(during.contains("diff --git a/api/gone.ts b/api/gone.ts\nunmerged\n"));
    bench.resolved();
    let after = bench.diff();
    assert_eq!(counted(&after), (2, 2), "{after}");
    assert!(after.contains("-main\n+main and task") && !after.contains("unmerged"));
}

#[test]
fn a_merge_of_another_branch_is_not_taken_for_the_base() {
    let bench = Bench::new("basing-other");
    bench.run(&["switch", "--quiet", "-c", "other", "main"]);
    bench.folder.write("repo/both.ts", "1\nother\n3\n");
    bench.commit("other");
    bench.run(&["switch", "--quiet", "task"]);
    let before = since(&programs(), &bench.path, "main");
    assert!(git(&programs(), &bench.path, &["merge", "other"]).is_err());
    assert_eq!(since(&programs(), &bench.path, "main"), before);
    assert!(!before.merging);
}

#[test]
fn an_unknown_base_is_used_as_it_is_named() {
    let bench = Bench::new("basing-unknown");
    for base in ["", "nowhere", "--output=x"] {
        assert_eq!(since(&programs(), &bench.path, base).at, base);
    }
}

#[test]
fn the_old_side_of_a_file_is_the_one_its_diff_was_made_from() {
    let bench = Bench::new("basing-lines");
    bench.main_moves();
    let old = || {
        let asked = "path=both.ts&side=old&from=1&count=3";
        range(&programs(), &bench.card, asked).unwrap().to_json()
    };
    assert!(old().contains(r#"["1","2","3"]"#), "{}", old());
    bench.merge();
    assert!(old().contains(r#"["1","main","3"]"#), "{}", old());
}

#[test]
fn a_rewind_past_a_merge_leaves_what_came_from_the_base() {
    let bench = Bench::new("basing-rewind");
    let at = tasks::snapshot(&programs(), &bench.card, "basing-1").unwrap();
    bench.main_moves();
    bench.merge();
    bench.resolved();
    bench.folder.write("repo/own.ts", "changed\n");
    bench.folder.write("repo/later.ts", "later\n");
    let listed = tasks::since(&programs(), &bench.card, (&at, "basing-2")).unwrap();
    let listed: Vec<&str> = listed.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(listed, ["later.ts", "own.ts"]);
    let kept = tasks::rewind(&programs(), &bench.card, (&at, "basing-3")).unwrap();
    assert_eq!(kept, ["both.ts"]);
    assert_eq!(bench.folder.read("repo/own.ts"), "own\n");
    assert_eq!(bench.folder.read("repo/a.ts"), "main\n");
    assert_eq!(bench.folder.read("repo/both.ts"), "1\nmain and task\n3\n");
    assert!(!bench.path.join("later.ts").exists() && bench.path.join("theirs.ts").exists());
}
