use super::{Checked, FINDINGS, read};
use crate::threads::{Changed, changed};
use crate::value::{text, whole};
use json::Value;

fn lines() -> Vec<Changed> {
    changed("diff --git a/src/a.ts b/src/a.ts\n@@ -1,2 +1,3 @@\n one\n-two\n+three\n+four\n")
}

fn found(answer: &str) -> Checked {
    read(answer, &lines()).unwrap()
}

fn one(fields: &str) -> Checked {
    found(&format!(r#"{{"findings":[{{{fields}}}]}}"#))
}

#[test]
fn a_finding_on_a_changed_line_is_kept_with_the_code_it_points_at() {
    let checked = found(
        "```json\n{\"findings\":[{\"title\":\"Two at once\",\"detail\":\"Read before the lock\",\"file\":\"src/a.ts\",\"line\":2},{\"title\":\"Gone\",\"file\":\"src/a.ts\",\"side\":\"old\",\"line\":2}]}\n```\nVerdict: approved",
    );
    assert_eq!((checked.findings.len(), checked.left), (2, 0));
    let first = &checked.findings[0];
    assert_eq!(
        (
            text(first, "code"),
            text(first, "side"),
            whole(first, "line")
        ),
        ("three", "new", Some(2))
    );
    assert_eq!(text(&checked.findings[1], "code"), "two");
}

#[test]
fn what_points_outside_the_changes_is_left_out_and_counted() {
    for fields in [
        r#""title":"T","file":"src/a.ts","line":1"#,
        r#""title":"T","file":"src/b.ts","line":2"#,
        r#""title":"T","file":"../src/a.ts","line":2"#,
        r#""title":"T","file":"/etc/passwd","line":2"#,
        r#""title":"T","file":"src/a.ts","line":-2"#,
        r#""title":"T","file":"src/a.ts","line":2.5"#,
        r#""title":"T","file":"src/a.ts","side":"left","line":2"#,
        r#""title":"  ","file":"src/a.ts","line":2"#,
        r#""title":7,"file":"src/a.ts","line":2"#,
        r#""file":"src/a.ts","line":2"#,
    ] {
        let checked = one(fields);
        assert_eq!((checked.findings.len(), checked.left), (0, 1), "{fields}");
    }
    let checked = found(r#"{"findings":["text",null,{}]}"#);
    assert_eq!((checked.findings.len(), checked.left), (0, 3));
}

#[test]
fn a_file_named_by_its_whole_path_on_the_server_is_the_changed_one() {
    let named = |file: &str| one(&format!(r#""title":"T","file":"{file}","line":2"#));
    let found = named("/home/b/board/tasks/task-1/src/a.ts");
    assert_eq!((found.findings.len(), found.left), (1, 0));
    assert_eq!(text(&found.findings[0], "path"), "src/a.ts");
    for file in [
        "/home/b/tasks/task-1/src/b.ts",
        "/home/b/tasks/task-1/other-src/a.ts",
        "/home/b/tasks/../src/a.ts",
        "/a.ts",
    ] {
        assert_eq!(named(file).left, 1, "{file}");
    }
}

#[test]
fn of_two_changed_files_a_whole_path_names_the_longest_that_fits() {
    let diff = |path: &str| format!("diff --git a/{path} b/{path}\n@@ -1,1 +1,2 @@\n one\n+two\n");
    let lines = changed(&[diff("a.ts"), diff("api/a.ts")].concat());
    let answer = r#"{"findings":[{"title":"T","file":"/w/task-1/api/a.ts","line":2}]}"#;
    let found = read(answer, &lines).unwrap();
    assert_eq!(text(&found.findings[0], "path"), "api/a.ts");
}

#[test]
fn what_is_left_out_is_kept_as_it_was_given_within_bounds() {
    let checked = one(r#""title":"T","file":"b/src/a.ts","line":2"#);
    let kept = checked.dropped[0].as_str().unwrap();
    assert!(kept.contains(r#""file":"b/src/a.ts""#), "{kept}");
    let long = format!(r#"{{"title":"{}"}}"#, "a".repeat(1_000));
    let mut many = found(&format!(r#"{{"findings":[{}]}}"#, vec![long; 12].join(",")));
    many.join(one(r#""title":"T","file":"src/b.ts","line":2"#));
    assert_eq!((many.left, many.dropped.len()), (13, 8));
    let short = |each: &json::Value| each.as_str().unwrap().chars().count() <= 501;
    assert!(many.dropped.iter().all(short));
    let kept = one(r#""title":"T","file":"src/a.ts","line":2"#);
    assert!(kept.dropped.is_empty());
}

#[test]
fn words_become_one_bounded_line_with_nothing_hidden_in_them() {
    let long = "a".repeat(1_000);
    let checked = one(&format!(
        r#""title":"Bad\n\u202eeman\u200b \u0007 here","detail":"{long}","file":"src/a.ts","line":2"#
    ));
    let first = &checked.findings[0];
    assert_eq!(text(first, "title"), "Bad eman here");
    assert_eq!(text(first, "detail").chars().count(), 300);
}

#[test]
fn a_flood_is_cut_and_a_repeated_finding_counts_once() {
    let each = |at: usize| format!(r#"{{"title":"T{at}","file":"src/a.ts","line":2}}"#);
    let many: Vec<String> = (0..500).map(each).collect();
    let checked = found(&format!(r#"{{"findings":[{}]}}"#, many.join(",")));
    assert_eq!(checked.findings.len(), FINDINGS);
    assert_eq!(checked.left, 500 - FINDINGS);
    let twice = format!(r#"{{"findings":[{},{}]}}"#, each(1), each(1));
    assert_eq!((found(&twice).findings.len(), found(&twice).left), (1, 0));
}

#[test]
fn the_risk_comes_with_the_findings_and_a_part_without_it_leaves_the_whole_without() {
    let scored = |rollout: u8| {
        found(&format!(
            r#"{{"findings":[],"risk":{{"context":1,"iteration":1,"review":1,"rollout":{rollout},"why":"A\nlabel"}}}}"#
        ))
    };
    let mut whole = scored(1);
    whole.join(scored(2));
    let kept = crate::risk::judged(whole.risk.as_ref(), "");
    assert_eq!(text(&kept, "line"), "C1 I1 R1 K2 = 5, autonomous");
    assert_eq!(text(&kept, "why"), "A label");
    whole.join(found(r#"{"findings":[]}"#));
    assert_eq!(whole.risk, None);
    let wrong = found(r#"{"findings":[],"risk":{"context":0}}"#);
    assert_eq!((wrong.risk, wrong.left), (None, 0));
}

#[test]
fn an_answer_that_is_not_the_asked_object_is_an_error_and_never_an_agreement() {
    for answer in [
        "",
        "Looks good to me",
        "{}",
        r#"{"findings":"none"}"#,
        r#"{"findings":[}"#,
        "} {",
    ] {
        assert!(read(answer, &lines()).is_err(), "{answer}");
    }
    let huge = format!(r#"{{"findings":[],"x":"{}"}}"#, "a".repeat(300_000));
    assert!(read(&huge, &lines()).is_err());
    assert_eq!(found(r#"{"findings":[]}"#), Checked::default());
}

#[test]
fn a_finding_says_whether_it_is_serious_only_in_the_form_asked_for() {
    let serious = |said: &str| {
        let found = one(&format!(r#""title":"T","file":"src/a.ts","line":2{said}"#));
        found.findings[0].get("serious").cloned()
    };
    assert_eq!(serious(r#","serious":true"#), Some(Value::Bool(true)));
    assert_eq!(serious(r#","serious":false"#), Some(Value::Bool(false)));
    assert_eq!((serious(""), serious(r#","serious":"no""#)), (None, None));
}
