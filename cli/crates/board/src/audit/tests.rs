use super::{Filter, Ledger};
use crate::testing::Scratch;
use crate::value::{list, text, whole};
use json::Value;
use std::path::Path;

const MODERN: &str = r#"{"resourceLogs":[{"resource":{"attributes":[]},"scopeLogs":[{"scope":{},"logRecords":[{"timeUnixNano":"1700000000000000000","severityText":"WARN","body":{"kvlistValue":{"values":[{"key":"class_name","value":{"stringValue":"API Activity"}},{"key":"activity_name","value":{"stringValue":"Update"}},{"key":"message","value":{"stringValue":"task move refused"}},{"key":"status_detail","value":{"stringValue":"refused"}},{"key":"src_endpoint","value":{"kvlistValue":{"values":[{"key":"name","value":{"stringValue":"web"}}]}}}]}},"attributes":[{"key":"user.id","value":{"stringValue":"bia"}},{"key":"user.name","value":{"stringValue":"Bia"}}]}]}]}]}"#;

fn filter(query: &str) -> Filter {
    Filter::asked(query).unwrap()
}

fn page(file: &Path, before: Option<u64>, filter: &Filter) -> Result<Value, String> {
    super::page(&Ledger::default(), file, (before, filter))
}

#[test]
fn the_audit_is_read_from_its_end_a_page_at_a_time_and_every_line_once() {
    let folder = Scratch::new("audit");
    let pad = "x".repeat(6_000);
    let line = |at: usize| format!("{{\"did\":\"act {at}\",\"pad\":\"{pad}\"}}\n");
    let all: String = (0..250).map(line).collect();
    folder.write("audit.jsonl", &all);
    let file = folder.0.join("audit.jsonl");
    let expected: Vec<String> = (0..250).rev().map(|at| format!("act {at}")).collect();
    for ledger in [Ledger::default(), Ledger::of(700_000)] {
        let mut seen = Vec::new();
        let mut before = None;
        loop {
            let asked = (before, &Filter::default());
            let read = super::page(&ledger, &file, asked).unwrap();
            let lines = list(&read, "lines").iter();
            seen.extend(lines.map(|line| text(line, "did").to_string()));
            before = whole(&read, "next").map(|next| next as u64);
            if before.is_none() {
                break;
            }
        }
        assert_eq!(seen, expected);
    }
}

#[test]
fn an_act_of_the_server_is_found_by_its_task_and_its_pull_request() {
    let folder = Scratch::new("audit-recorded");
    let merged = |task: &str, pull: &str| super::recorded(&folder.0, "task merge", (task, pull));
    assert!(!merged("t7", "https://g/A/7"));
    let line = |who: &str, did: &str, pull: &str| {
        let body = format!(
            r#"{{"class_name":"API Activity","message":"{did}","resources":[{{"type":"task","uid":"t7"}}],"unmapped":{{"method":"squash","pull":"{pull}"}}}}"#
        );
        let body = telemetry::logs::any(&json::parse(&body).unwrap()).to_json();
        format!(
            r#"{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{{"body":{body},"attributes":[{{"key":"user.id","value":{{"stringValue":"{who}"}}}}]}}]}}]}}]}}"#
        )
    };
    let lines = [
        line("server", "task merge", "https://g/A/70"),
        line("ana", "task merge", "https://g/A/8"),
        line("server", "task fix", "https://g/A/9"),
        line("server", "task merge", "https://g/A/6"),
    ];
    folder.write("logs/audit.jsonl", &format!("{}\n", lines.join("\n")));
    assert!(merged("t7", "https://g/A/6") && merged("t7", "https://g/A/70"));
    for (task, pull) in [("t7", "7"), ("t7", "8"), ("t7", "9"), ("t8", "6")] {
        assert!(
            !merged(task, &format!("https://g/A/{pull}")),
            "{task} {pull}"
        );
    }
    assert!(!merged("t7", ""));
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
    folder.write("audit.jsonl", &format!("{}\n", lines.join("\n")));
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
fn what_an_older_version_kept_of_passkeys_is_still_read_and_found() {
    let folder = Scratch::new("audit-passkeys");
    let line = |class: &str, did: &str| {
        format!(
            r#"{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{{"timeUnixNano":"1700000000000000000","body":{{"kvlistValue":{{"values":[{{"key":"class_name","value":{{"stringValue":"{class}"}}}},{{"key":"message","value":{{"stringValue":"{did}"}}}}]}}}}}}]}}]}}]}}"#
        )
    };
    let kept = [
        r#"{"id":"ana","name":"Ana","did":"passkey refused"}"#.to_string(),
        line("User Management", "passkey added"),
        line("Authentication", "enter with a passkey"),
    ];
    folder.write("audit.jsonl", &format!("{}\n", kept.join("\n")));
    let file = folder.0.join("audit.jsonl");
    let found = |query: &str| -> Vec<String> {
        let page = page(&file, None, &filter(query)).unwrap();
        let lines = list(&page, "lines");
        lines
            .iter()
            .map(|line| text(line, "did").to_string())
            .collect()
    };
    assert_eq!(
        found(""),
        ["enter with a passkey", "passkey added", "passkey"]
    );
    assert_eq!(found("did=passkey+added"), ["passkey added"]);
}

#[test]
fn a_filter_few_records_hold_finds_them_all_in_one_page() {
    let folder = Scratch::new("audit");
    let line = |at: usize| {
        let who = if at.is_multiple_of(900) { "ana" } else { "bia" };
        format!("{{\"id\":\"{who}\",\"did\":\"act {at}\"}}\n")
    };
    folder.write("audit.jsonl", &(0..3_000).map(line).collect::<String>());
    let found = page(&folder.0.join("audit.jsonl"), None, &filter("who=ana")).unwrap();
    assert_eq!(list(&found, "lines").len(), 4);
    assert_eq!(whole(&found, "next"), None);
}

#[test]
fn a_page_of_what_people_did_skips_the_program_s_and_the_agent_s_records_however_many() {
    let folder = Scratch::new("audit");
    let own = "{\"id\":\"server\",\"did\":\"session start\"}\n".repeat(400);
    let ana = "{\"id\":\"ana\",\"did\":\"task create\"}\n";
    let agent = "{\"id\":\"ana\",\"did\":\"tool\",\"tool\":\"Read\"}\n".repeat(400);
    folder.write("audit.jsonl", &format!("{ana}{own}{agent}"));
    let file = folder.0.join("audit.jsonl");
    let found = page(&file, None, &filter("by=people")).unwrap();
    assert_eq!(list(&found, "lines").len(), 1);
    assert_eq!(whole(&found, "next"), None);
    assert_eq!(text(&list(&found, "lines")[0], "did"), "task create");
    let agents = page(&file, None, &filter("by=agents")).unwrap();
    let used = |line: &Value| text(line, "did") == "tool" && text(line, "who") == "ana";
    assert!(list(&agents, "lines").iter().all(used));
    let all = page(&file, None, &filter("")).unwrap();
    assert_eq!(list(&all, "lines").len(), 100);
}
