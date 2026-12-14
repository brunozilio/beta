use super::{Op, script, unified};

#[test]
fn script_works_on_any_sequence() {
    let ops = script(&['a', 'b', 'c'], &['a', 'x', 'c']);
    assert_eq!(ops, vec![Op::Keep, Op::Delete, Op::Insert, Op::Keep]);
}

#[test]
fn same_text_has_no_diff() {
    assert_eq!(unified("f", "a\n", "a\n"), None);
}

#[test]
fn one_changed_line_keeps_three_lines_of_context() {
    let before = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
    let after = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n";
    assert_eq!(
        unified("f", before, after).unwrap(),
        "--- f\n+++ f\n@@ -2,7 +2,7 @@\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n"
    );
}

#[test]
fn a_new_file_is_all_additions() {
    assert_eq!(
        unified("f", "", "a\nb\n").unwrap(),
        "--- f\n+++ f\n@@ -0,0 +1,2 @@\n+a\n+b\n"
    );
}

#[test]
fn far_apart_changes_get_their_own_hunks() {
    let before: String = (1..=20).map(|n| format!("{n}\n")).collect();
    let after: String = (1..=20)
        .filter(|n| *n != 19)
        .map(|n| {
            if n == 2 {
                "two\n".to_string()
            } else {
                format!("{n}\n")
            }
        })
        .collect();
    let diff = unified("f", &before, &after).unwrap();
    assert_eq!(diff.matches("@@ -").count(), 2);
    assert!(diff.contains("-2\n+two\n"));
    assert!(diff.contains("@@ -16,5 +16,4 @@\n 16\n 17\n 18\n-19\n 20\n"));
}

#[test]
fn interleaved_changes_keep_the_shared_lines() {
    let diff = unified("f", "a\nb\nc\nd\n", "a\nx\nc\ny\n").unwrap();
    assert_eq!(
        diff,
        "--- f\n+++ f\n@@ -1,4 +1,4 @@\n a\n-b\n+x\n c\n-d\n+y\n"
    );
}
