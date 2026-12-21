use super::{By, note, path, record, waiting};
use json::Value;
use telemetry::logs::{pairs, plain, records};

struct Read {
    body: Value,
    attributes: Value,
    record: Value,
}

fn read(line: &str) -> Read {
    let line = json::parse(line).unwrap();
    let record = records(&line)[0].clone();
    let body = plain(record.get("body").unwrap());
    let attributes = pairs(record.get("attributes").unwrap().as_array().unwrap());
    Read {
        body,
        attributes,
        record,
    }
}

fn said<'a>(value: &'a Value, path: &str) -> &'a str {
    let mut at = value;
    for key in path.split('.') {
        at = at.get(key).unwrap_or(&Value::Null);
    }
    at.as_str().unwrap_or("")
}

fn strings(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(fields) => fields.iter().for_each(|(_, item)| strings(item, found)),
        _ => {}
    }
}

#[test]
fn each_act_is_one_otlp_log_line_that_nothing_in_it_can_break() {
    let home = std::env::temp_dir().join(format!("remote-audit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    note(
        &home,
        ("sso:1", "ana\n{}"),
        "start",
        &[("workspace", "/w"), ("session", "")],
    );
    note(&home, ("owner", "owner"), "end", &[("session", "s1")]);
    let text = std::fs::read_to_string(path(&home)).unwrap();
    let lines: Vec<Read> = text.lines().map(read).collect();
    assert_eq!(lines.len(), 2);
    let named = lines[0].attributes.get("user.name").unwrap().as_str();
    assert_eq!(named, Some("ana\n{}"));
    assert_eq!(said(&lines[0].body, "unmapped.workspace"), "/w");
    assert!(lines[0].body.get("actor").unwrap().get("session").is_none());
    assert_eq!(said(&lines[1].body, "message"), "end");
    assert_eq!(said(&lines[1].body, "actor.session.uid"), "s1");
    let _ = std::fs::remove_dir_all(&home);
}

const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";

fn refused() -> Read {
    let fields = [
        ("role", "admin"),
        ("via", "web"),
        ("task", "t-9"),
        ("tool", "Bash"),
        ("trace", TRACE),
        ("span", "b7ad6b7169203331"),
    ];
    let line = record(
        1_700_000_000_123,
        ("ana", "Ana"),
        "task create refused",
        &fields,
    );
    assert!(line.get("resourceLogs").is_some());
    read(&line.to_json())
}

#[test]
fn a_record_is_an_otlp_log_record_with_its_time_severity_trace_and_who() {
    let line = refused();
    let at = line.record.get("timeUnixNano").unwrap().as_str();
    assert_eq!(at, Some("1700000000123000000"));
    assert_eq!(said(&line.record, "severityText"), "WARN");
    assert_eq!(said(&line.record, "traceId"), TRACE);
    assert_eq!(said(&line.record, "spanId"), "b7ad6b7169203331");
    let event = format!("{}.audit.api_activity", sys::brand::name());
    assert_eq!(said(&line.record, "eventName"), event);
    let attributes = line.attributes.to_json();
    let expected = format!(
        r#"{{"user.id":"ana","user.name":"Ana","user.roles":["admin"],"event.name":"{event}"}}"#
    );
    assert_eq!(attributes, expected);
}

#[test]
fn a_record_s_body_is_an_ocsf_event_of_its_class() {
    let body = refused().body;
    let number = |key: &str| body.get(key).and_then(Value::as_f64);
    assert_eq!(number("class_uid"), Some(6003.0));
    assert_eq!(number("activity_id"), Some(1.0));
    assert_eq!(number("type_uid"), Some(600_301.0));
    assert_eq!(number("status_id"), Some(2.0));
    assert_eq!(said(&body, "status_detail"), "refused");
    assert_eq!(said(&body, "api.operation"), "task create");
    assert_eq!(said(&body, "src_endpoint.name"), "web");
    assert_eq!(said(&body, "actor.user.type"), "Admin");
    assert_eq!(said(&body, "unmapped.tool"), "Bash");
    let resources = body.get("resources").unwrap().to_json();
    assert_eq!(resources, r#"[{"type":"task","uid":"t-9"}]"#);
    assert!(body.get("unmapped").unwrap().get("task").is_none());
}

#[test]
fn a_record_holds_only_who_acted_what_was_done_and_the_fields_given() {
    let fields = [
        ("via", "phone"),
        ("command", "review"),
        ("connector", "tracker"),
    ];
    let line = record(5, ("bia", "Bia"), "reconnect", &fields);
    let mut found = Vec::new();
    strings(&read(&line.to_json()).body, &mut found);
    let given = [
        "phone",
        "review",
        "tracker",
        "bia",
        "Bia",
        "reconnect",
        "connector",
    ];
    let fixed = [
        "Identity & Access Management",
        "Entity Management",
        "Update",
        "Entity Management: Update",
        "Informational",
        "Success",
        "User",
        "audit",
        super::ocsf::VERSION,
        env!("CARGO_PKG_VERSION"),
        sys::brand::name(),
    ];
    for text in found {
        assert!(
            given.contains(&text.as_str()) || fixed.contains(&text.as_str()),
            "{text}"
        );
    }
}

#[test]
fn whoever_acts_crosses_the_wire_whole_and_a_stranger_does_not() {
    let owner = By::owner("terminal");
    assert_eq!(By::read(&owner.value()), Some(owner));
    for wrong in [
        "{}",
        r#"{"id":"ana","name":"ana","role":"king","via":"web"}"#,
        r#"{"id":"ana","name":"ana","role":"admin","via":"radio"}"#,
        r#"{"id":"","name":"ana","role":"admin","via":"web"}"#,
    ] {
        assert_eq!(By::read(&json::parse(wrong).unwrap()), None, "{wrong}");
    }
}

#[test]
fn a_line_that_could_not_be_written_waits_and_goes_before_the_next_one() {
    let home = std::env::temp_dir().join(format!("remote-audit-left-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(path(&home)).unwrap();
    note(&home, ("owner", "owner"), "first", &[]);
    note(&home, ("owner", "owner"), "second", &[]);
    assert_eq!(waiting(&home), 2);
    std::fs::remove_dir(path(&home)).unwrap();
    note(&home, ("owner", "owner"), "third", &[]);
    assert_eq!(waiting(&home), 0);
    let text = std::fs::read_to_string(path(&home)).unwrap();
    let did = |line: &str| said(&read(line).body, "message").to_string();
    let all: Vec<String> = text.lines().map(did).collect();
    assert_eq!(all, ["first", "second", "third"]);
    let told = std::fs::read_to_string(crate::journal::path(&home)).unwrap();
    assert_eq!(told.matches("the audit is not being written").count(), 1);
    let _ = std::fs::remove_dir_all(&home);
}
