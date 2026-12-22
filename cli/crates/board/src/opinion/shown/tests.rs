use super::{ALL, FILE, shown};

const DIFF: &str = "diff --git a/a.ts b/a.ts\nindex 1..2 100644\n--- a/a.ts\n+++ b/a.ts\n@@ -1,3 +1,3 @@ head\n one\n-two\n+three\n four\n\\ No newline at end of file\ndiff --git a/b.ts b/b.ts\nnew file mode 100644\n--- /dev/null\n+++ b/b.ts\n@@ -0,0 +1 @@\n+five\n";

#[test]
fn every_line_carries_the_number_it_has_on_its_own_side() {
    let shown = shown(DIFF);
    assert_eq!(
        shown.text,
        "=== a.ts\n@@\n     1 | one\n-    2 | two\n+    2 | three\n     3 | four\n\n=== b.ts\nnew file mode 100644\n@@\n+    1 | five\n\n"
    );
    assert!(shown.skipped.is_empty());
}

fn grown(path: &str, size: usize) -> String {
    let line = "x".repeat(99);
    let lines = format!("+{line}\n").repeat(size / 100);
    format!("diff --git a/{path} b/{path}\n@@ -0,0 +1 @@\n{lines}")
}

#[test]
fn a_file_too_big_to_read_is_named_apart_and_the_whole_stays_bounded() {
    let shown = shown(&format!("{}{DIFF}", grown("big.lock", FILE + 100)));
    assert_eq!(shown.skipped, ["big.lock"]);
    assert!(shown.text.starts_with("=== a.ts"));
    let many: String = (0..12)
        .map(|at| grown(&format!("{at}.ts"), FILE / 2))
        .collect();
    let shown = super::shown(&many);
    assert!(shown.text.len() <= ALL && !shown.skipped.is_empty());
}
