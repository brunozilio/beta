use super::page;
use crate::testing::Scratch;
use crate::value::{list, text, whole};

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
        let read = page(&file, before, "").unwrap();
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
    let none = page(&file, None, "").unwrap();
    assert_eq!(none.to_json(), r#"{"lines":[],"next":null}"#);
    let lines = [
        r#"{"did":"run","name":"Ana"}"#,
        "not json",
        r#"{"did":"approve","name":"Bia"}"#,
    ];
    folder.write("audit.jsonl", &lines.join("\n"));
    let found = page(&file, None, " ANA ").unwrap();
    assert_eq!(list(&found, "lines").len(), 1);
    assert_eq!(list(&page(&file, None, "").unwrap(), "lines").len(), 2);
}
