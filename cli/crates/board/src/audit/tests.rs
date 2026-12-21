use super::{Filter, facets, page};
use crate::testing::Scratch;
use crate::value::{list, text, whole};

const MODERN: &str = r#"{"resourceLogs":[{"resource":{"attributes":[]},"scopeLogs":[{"scope":{},"logRecords":[{"timeUnixNano":"1700000000000000000","severityText":"WARN","body":{"kvlistValue":{"values":[{"key":"class_name","value":{"stringValue":"API Activity"}},{"key":"activity_name","value":{"stringValue":"Update"}},{"key":"message","value":{"stringValue":"task move refused"}},{"key":"status_detail","value":{"stringValue":"refused"}},{"key":"src_endpoint","value":{"kvlistValue":{"values":[{"key":"name","value":{"stringValue":"web"}}]}}}]}},"attributes":[{"key":"user.id","value":{"stringValue":"bia"}},{"key":"user.name","value":{"stringValue":"Bia"}}]}]}]}]}"#;

fn filter(query: &str) -> Filter {
    Filter::asked(query).unwrap()
}

#[test]
fn the_audit_is_read_from_its_end_a_page_at_a_time_and_every_line_once() {
    let folder = Scratch::new("audit");
    let pad = "x".repeat(6_000);
    let line = |at: usize| format!("{{\"did\":\"act {at}\",\"pad\":\"{pad}\"}}\n");
    let all: String = (0..250).map(line).collect();
    folder.write("audit.jsonl", &all);
    let file = folder.0.join("audit.jsonl");
    let mut seen = Vec::new();
    let mut before = None;
    loop {
        let read = page(&file, before, &Filter::default()).unwrap();
        let lines = list(&read, "lines").iter();
        seen.extend(lines.map(|line| text(line, "did").to_string()));
        before = whole(&read, "next").map(|next| next as u64);
        if before.is_none() {
            break;
        }
    }
    let expected: Vec<String> = (0..250).rev().map(|at| format!("act {at}")).collect();
    assert_eq!(seen, expected);
}

#[test]
fn a_search_looks_in_every_field_and_a_missing_or_broken_audit_is_no_error() {
    let folder = Scratch::new("audit");
    let file = folder.0.join("audit.jsonl");
    let none = page(&file, None, &Filter::default()).unwrap();
    assert_eq!(none.to_json(), r#"{"lines":[],"next":null}"#);
    let lines = [
        r#"{"did":"run","name":"Ana"}"#,
        "not json",
        r#"{"did":"approve","name":"Bia"}"#,
    ];
    folder.write("audit.jsonl", &lines.join("\n"));
    let found = page(&file, None, &filter("q=%20ANA%20")).unwrap();
    assert_eq!(list(&found, "lines").len(), 1);
    let all = page(&file, None, &Filter::default()).unwrap();
    assert_eq!(list(&all, "lines").len(), 2);
}

#[test]
fn old_and_new_lines_are_read_together_and_filtered_alike() {
    let folder = Scratch::new("audit");
    let old = r#"{"at":"2023-11-14T22:13:20Z","id":"ana","name":"Ana","role":"admin","via":"terminal","did":"run failed","command":"access"}"#;
    folder.write("audit.jsonl", &format!("{old}\n{MODERN}\n"));
    let file = folder.0.join("audit.jsonl");
    let all = page(&file, None, &Filter::default()).unwrap();
    let lines = list(&all, "lines");
    assert_eq!(lines.len(), 2);
    assert_eq!(text(&lines[0], "did"), "task move");
    assert_eq!(text(&lines[0], "outcome"), "refused");
    assert_eq!(text(&lines[0], "class"), "API Activity");
    assert_eq!(text(&lines[1], "did"), "run");
    assert_eq!(text(&lines[1], "outcome"), "failed");
    assert_eq!(whole(&lines[0], "at"), whole(&lines[1], "at"));
    for (query, expected) in [
        ("who=bia", "task move"),
        ("outcome=failed", "run"),
        ("via=web", "task move"),
        ("did=run", "run"),
        ("q=access", "run"),
        (
            "since=1700000000000&until=1700000000001&outcome=refused",
            "task move",
        ),
    ] {
        let found = page(&file, None, &filter(query)).unwrap();
        let shown: Vec<&str> = list(&found, "lines")
            .iter()
            .map(|line| text(line, "did"))
            .collect();
        assert_eq!(shown, [expected], "{query}");
    }
    let later = page(&file, None, &filter("since=1700000000001")).unwrap();
    assert!(list(&later, "lines").is_empty());
}

#[test]
fn the_facets_name_the_people_actions_and_ways_seen() {
    let folder = Scratch::new("audit");
    let old = r#"{"id":"ana","name":"Ana","via":"terminal","did":"run refused"}"#;
    folder.write("audit.jsonl", &format!("{old}\n{MODERN}\n{old}\n"));
    let found = facets(&folder.0.join("audit.jsonl")).unwrap();
    let expected = concat!(
        r#"{"people":[{"id":"ana","name":"Ana"},{"id":"bia","name":"Bia"}],"#,
        r#""actions":[{"id":"run","name":"run"},{"id":"task move","name":"task move"}],"#,
        r#""ways":[{"id":"terminal","name":"terminal"},{"id":"web","name":"web"}]}"#
    );
    assert_eq!(found.to_json(), expected);
    let missing = facets(&folder.0.join("none.jsonl")).unwrap();
    assert_eq!(missing.to_json(), r#"{"people":[],"actions":[],"ways":[]}"#);
}
