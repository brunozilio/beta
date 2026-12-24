use super::{ALL, LINE, parts};

const DIFF: &str = "diff --git a/a.ts b/a.ts\nindex 1..2 100644\n--- a/a.ts\n+++ b/a.ts\n@@ -1,3 +1,3 @@ head\n one\n-two\n+three\n four\n\\ No newline at end of file\ndiff --git a/b.ts b/b.ts\nnew file mode 100644\n--- /dev/null\n+++ b/b.ts\n@@ -0,0 +1 @@\n+five\n";

#[test]
fn every_line_carries_the_number_it_has_on_its_own_side() {
    let parts = parts(DIFF);
    assert_eq!(
        parts[0].text,
        "=== a.ts\n@@\n     1 | one\n-    2 | two\n+    2 | three\n     3 | four\n\n=== b.ts\nnew file mode 100644\n@@\n+    1 | five\n\n"
    );
    assert_eq!((parts.len(), parts[0].files.len()), (1, 2));
    assert!(super::parts("").is_empty());
}

fn grown(path: &str, lines: usize) -> String {
    let each = |at: usize| format!("+{path} {at} {}\n", "x".repeat(80));
    let lines: String = (1..=lines).map(each).collect();
    format!("diff --git a/{path} b/{path}\n@@ -0,0 +1 @@\n{lines}")
}

fn whole(diff: &str, wanted: &[(&str, usize)]) -> usize {
    let parts = parts(diff);
    for part in &parts {
        assert!(part.text.len() <= ALL && part.text.starts_with("=== "));
    }
    let all: String = parts.iter().map(|part| part.text.as_str()).collect();
    let read = all.lines().filter(|line| line.starts_with('+'));
    let read: Vec<&str> = read.map(|line| line.trim_end_matches('x')).collect();
    let each = |(path, lines): &(&str, usize)| {
        let path = path.to_string();
        (1..=*lines).map(move |at| format!("+{at:>5} | {path} {at} "))
    };
    assert_eq!(read, wanted.iter().flat_map(each).collect::<Vec<_>>());
    parts.len()
}

#[test]
fn many_files_are_read_in_parts_and_none_is_left_out_or_cut() {
    let names: Vec<String> = (10..40).map(|at| format!("{at}.ts")).collect();
    let diff: String = names.iter().map(|name| grown(name, 300)).collect();
    let wanted: Vec<(&str, usize)> = names.iter().map(|name| (name.as_str(), 300)).collect();
    assert!(whole(&diff, &wanted) > 2);
    let files: Vec<String> = parts(&diff)
        .into_iter()
        .flat_map(|part| part.files)
        .collect();
    assert_eq!(files, names);
}

#[test]
fn a_file_bigger_than_a_part_goes_on_in_the_next_under_its_own_name() {
    let diff = format!("{}{}", grown("a.lock", 9_000), grown("z.ts", 10));
    assert!(whole(&diff, &[("a.lock", 9_000), ("z.ts", 10)]) > 2);
    let parts = parts(&diff);
    assert_eq!(parts[1].files[0], "a.lock");
    assert!(parts[1].text.starts_with("=== a.lock\n+"));
}

#[test]
fn a_line_longer_than_a_part_is_read_in_pieces_that_keep_its_number() {
    let code = "é".repeat(ALL);
    let diff = format!("diff --git a/a.js b/a.js\n@@ -0,0 +1 @@\n+{code}\n+end\n");
    let parts = parts(&diff);
    let all: String = parts.iter().map(|part| part.text.as_str()).collect();
    assert_eq!(all.matches('é').count(), ALL);
    assert_eq!(all.matches("+    1 | ").count(), ALL / LINE);
    assert_eq!(all.matches("+    2 | end").count(), 1);
    assert!(parts.iter().all(|part| part.text.len() <= ALL));
}
