use super::entry;
use json::Value;

fn read(line: &str) -> Value {
    entry(json::parse(line).unwrap()).unwrap().value()
}

fn said<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn pairs(value: &Value) -> Vec<(String, String)> {
    let all = value.get("fields").and_then(Value::as_array).unwrap();
    let pair = |each: &Value| {
        let both = each.as_array().unwrap();
        let text = |at: usize| both[at].as_str().unwrap().to_string();
        (text(0), text(1))
    };
    all.iter().map(pair).collect()
}

#[test]
fn an_old_line_keeps_its_own_fields_and_links() {
    let line = r#"{"at":"2024-01-02T03:04:05Z","id":"ana","name":"Ana","role":"admin","via":"web","did":"task move","task":"t1","project":"p1","session":"s1","column":"Done"}"#;
    let shown = read(line);
    assert_eq!(said(&shown, "did"), "task move");
    assert_eq!(said(&shown, "outcome"), "done");
    assert_eq!(said(&shown, "class"), "");
    assert_eq!(shown.get("at").unwrap().as_f64(), Some(1_704_164_645_000.0));
    let links = shown.get("links").unwrap().to_json();
    assert_eq!(
        links,
        r#"{"task":"t1","project":"p1","session":"s1","person":"ana"}"#
    );
    let fields = pairs(&shown);
    assert!(fields.contains(&("column".to_string(), "Done".to_string())));
    assert!(fields.contains(&("did".to_string(), "task move".to_string())));
    assert_eq!(shown.get("record").unwrap(), &json::parse(line).unwrap());
}

#[test]
fn a_log_record_shows_its_class_its_attributes_flattened_and_what_it_names() {
    let body = r#"{"class_name":"API Activity","activity_name":"Update","message":"task move","time":1700000000000,"actor":{"user":{"uid":"bia","name":"Bia"},"session":{"uid":"s9"}},"src_endpoint":{"name":"phone"},"resources":[{"type":"task","uid":"t7"},{"type":"project","uid":"p3"}],"unmapped":{"column":"Done"}}"#;
    let encoded = telemetry::logs::any(&json::parse(body).unwrap()).to_json();
    let line = format!(
        r#"{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{{"timeUnixNano":"1700000000000000000","eventName":"beta.audit.api_activity","traceId":"0af7651916cd43dd8448eb211c80319c","body":{encoded},"attributes":[{{"key":"user.id","value":{{"stringValue":"bia"}}}},{{"key":"user.roles","value":{{"arrayValue":{{"values":[{{"stringValue":"operator"}}]}}}}}}]}}]}}]}}]}}"#
    );
    let shown = read(&line);
    assert_eq!(said(&shown, "who"), "bia");
    assert_eq!(said(&shown, "role"), "operator");
    assert_eq!(said(&shown, "via"), "phone");
    assert_eq!(said(&shown, "class"), "API Activity");
    assert_eq!(said(&shown, "activity"), "Update");
    assert_eq!(shown.get("at").unwrap().as_f64(), Some(1_700_000_000_000.0));
    let links = shown.get("links").unwrap().to_json();
    assert_eq!(
        links,
        r#"{"task":"t7","project":"p3","session":"s9","person":"bia"}"#
    );
    let fields = pairs(&shown);
    for (key, value) in [
        ("user.roles", "operator"),
        ("actor.user.name", "Bia"),
        ("resources.1.uid", "p3"),
        ("unmapped.column", "Done"),
        ("time", "1700000000000"),
        ("traceId", "0af7651916cd43dd8448eb211c80319c"),
    ] {
        assert!(
            fields.contains(&(key.to_string(), value.to_string())),
            "{key}"
        );
    }
}

#[test]
fn a_line_that_is_no_object_is_no_entry() {
    assert!(entry(json::parse("[1]").unwrap()).is_none());
    assert!(entry(json::parse("3").unwrap()).is_none());
}

#[test]
fn what_the_program_does_by_itself_is_told_from_what_people_and_the_agent_do() {
    let own = |line: &str| read(line).get("own") == Some(&Value::Bool(true));
    let program = [
        r#"{"id":"server","did":"session start"}"#,
        r#"{"id":"daemon","did":"run","command":"access list"}"#,
        r#"{"id":"owner","did":"run","command":"server"}"#,
        r#"{"id":"owner","did":"run","command":"daemon run"}"#,
        r#"{"id":"owner","did":"server start"}"#,
        r#"{"id":"owner","did":"daemon web on"}"#,
        r#"{"id":"server","did":"task title","task":"t1"}"#,
        r#"{"id":"server","did":"task priority","task":"t1","priority":"high"}"#,
        r#"{"id":"server","did":"task type","task":"t1","taskType":"bug"}"#,
    ];
    let people = [
        r#"{"id":"ana","did":"session start"}"#,
        r#"{"id":"agent","did":"tool","tool":"Bash"}"#,
        r#"{"id":"owner","did":"run","command":"access add"}"#,
        r#"{"id":"owner","did":"run","command":"daemon restart"}"#,
        r#"{"id":"server","did":"pull request open","task":"t1"}"#,
        r#"{"did":"enter refused"}"#,
    ];
    for line in program {
        assert!(own(line), "{line}");
    }
    for line in people {
        assert!(!own(line), "{line}");
    }
}

#[test]
fn what_an_agent_did_is_told_apart_and_still_names_the_person_it_worked_for() {
    let agent = |line: &str| read(line).get("agent") == Some(&Value::Bool(true));
    let used = r#"{"id":"ana","name":"Ana","did":"tool failed","tool":"Bash"}"#;
    assert!(agent(used));
    assert_eq!(said(&read(used), "who"), "ana");
    assert!(agent(
        r#"{"id":"ana","did":"agent start","agent":"explore"}"#
    ));
    assert!(!agent(r#"{"id":"ana","did":"approve","tool":"Bash"}"#));
    assert!(!agent(r#"{"id":"ana","did":"agent stop"}"#));
}
