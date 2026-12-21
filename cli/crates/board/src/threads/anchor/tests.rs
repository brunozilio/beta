use super::{anchored, changed, find};
use crate::threads::model::Thread;

const DIFF: &str = "diff --git a/api/a.ts b/api/a.ts
index 1..2 100644
--- a/api/a.ts
+++ b/api/a.ts
@@ -1,4 +1,5 @@
 keep
-gone
+one
+two
 keep
@@ -10,2 +11,2 @@ fn x
-old ten
+new eleven
 tail
";

fn thread(side: &str, line: u64, code: &str) -> Thread {
    Thread {
        id: "t".into(),
        path: "api/a.ts".into(),
        side: side.into(),
        line,
        code: code.into(),
        outdated: false,
        comments: Vec::new(),
        resolved: None,
        reopened: None,
        rev: 1,
        sent: 0,
        sent_at: None,
    }
}

#[test]
fn a_diff_gives_each_changed_line_with_its_side_number_and_text() {
    let lines = changed(DIFF);
    let shown: Vec<(&str, u64, &str)> = lines
        .iter()
        .map(|each| (each.side, each.line, each.text.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("old", 2, "gone"),
            ("new", 2, "one"),
            ("new", 3, "two"),
            ("old", 10, "old ten"),
            ("new", 11, "new eleven")
        ]
    );
    assert!(lines.iter().all(|each| each.path == "api/a.ts"));
    assert!(find(&lines, "api/a.ts", "new", 4).is_none());
    assert!(find(&lines, "api/b.ts", "new", 2).is_none());
}

#[test]
fn a_thread_stays_on_its_line_while_the_line_is_the_same() {
    let mut threads = vec![thread("new", 3, "two"), thread("old", 2, "gone")];
    assert!(!anchored(&mut threads, DIFF));
    assert!(threads.iter().all(|each| !each.outdated));
}

#[test]
fn a_thread_follows_its_line_when_lines_above_it_move() {
    let moved = DIFF.replace(
        "@@ -1,4 +1,5 @@\n keep\n",
        "@@ -1,4 +1,6 @@\n keep\n+added\n",
    );
    let mut threads = vec![thread("new", 3, "two")];
    assert!(anchored(&mut threads, &moved));
    assert_eq!((threads[0].line, threads[0].outdated), (4, false));
}

#[test]
fn a_thread_whose_line_changed_is_outdated_and_kept_where_it_was() {
    let changed = DIFF.replace("+two", "+three");
    let mut threads = vec![thread("new", 3, "two")];
    assert!(anchored(&mut threads, &changed));
    assert_eq!((threads[0].line, threads[0].outdated), (3, true));
    assert!(anchored(&mut threads, DIFF));
    assert!(!threads[0].outdated);
    let mut blank = vec![thread("new", 9, "")];
    anchored(&mut blank, DIFF);
    assert!(blank[0].outdated);
    let mut gone = vec![thread("new", 3, "two")];
    anchored(&mut gone, "");
    assert!(gone[0].outdated);
}
