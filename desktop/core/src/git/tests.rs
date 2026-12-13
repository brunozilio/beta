use super::*;

#[test]
fn a_change_is_shown_beside_what_it_replaced() {
    let lines = vec![
        (Line::Same, " a".to_string()),
        (Line::Removed, "-b".to_string()),
        (Line::Added, "+c".to_string()),
        (Line::Added, "+d".to_string()),
    ];
    let rows = side_by_side(&lines);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[1],
        (
            Some((Line::Removed, "b".to_string())),
            Some((Line::Added, "c".to_string()))
        )
    );
    assert_eq!(rows[2], (None, Some((Line::Added, "d".to_string()))));
}

#[test]
fn worktrees_come_with_their_branches() {
    let listed = "worktree /r\nHEAD 1\nbranch refs/heads/main\n\nworktree /r/.agents/worktrees/x\nHEAD 2\ndetached\n";
    let found = parse_worktrees(listed);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].branch, "main");
    assert_eq!(found[1].branch, "(detached)");
}

#[test]
fn a_diff_counts_what_each_file_gained_and_lost() {
    let text = "diff --git a/src/x.rs b/src/x.rs\nindex 1..2\n--- a/src/x.rs\n+++ b/src/x.rs\n@@ -1,2 +1,2 @@\n a\n-b\n+c\n+d\n";
    let files = parse_diff(text);
    assert_eq!(files.len(), 1);
    assert_eq!(
        (files[0].path.as_str(), files[0].added, files[0].removed),
        ("src/x.rs", 2, 1)
    );
    assert_eq!(files[0].lines.first().map(|line| line.0), Some(Line::Hunk));
}
