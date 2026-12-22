use super::counted;

#[test]
fn a_diff_counts_added_and_removed_lines_not_its_headers() {
    assert_eq!(
        counted("--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-a\n+b\n+c\n"),
        (2, 1)
    );
}
