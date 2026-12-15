use super::{Flow, Written, flows, put, put_flows, taken};
use json::Value;

#[test]
fn written_documents_cross_the_wire_unchanged() {
    let listed = vec![
        Written::new("brief", "---\nname: brief\n---\nAsk."),
        Written::new("plan", "body"),
    ];
    let answer = json::Value::Object(vec![("skills".to_string(), put(&listed))]);
    assert_eq!(taken(&answer, "skills").unwrap(), listed);
}

#[test]
fn a_missing_list_is_empty() {
    let answer = json::parse("{}").unwrap();
    assert!(taken(&answer, "agents").unwrap().is_empty());
}

#[test]
fn an_entry_without_its_document_is_refused() {
    let answer = json::parse(r#"{"skills":[{"name":"brief"}]}"#).unwrap();
    let refused = taken(&answer, "skills").unwrap_err();
    assert!(refused.contains("`document`"), "{refused}");
}

#[test]
fn a_document_past_the_limit_is_refused() {
    let large = "x".repeat(256 * 1024 + 1);
    let answer = json::Value::Object(vec![(
        "agents".to_string(),
        put(&[Written::new("big", &large)]),
    )]);
    assert!(taken(&answer, "agents").unwrap_err().contains("big"));
}

#[test]
fn workflows_cross_with_their_flow_and_one_without_it_is_refused() {
    let flow = Flow {
        name: "nightly".to_string(),
        document: "doc".to_string(),
        flow: "{}".to_string(),
    };
    let answer = Value::Object(vec![(
        "workflows".to_string(),
        put_flows(std::slice::from_ref(&flow)),
    )]);
    assert_eq!(flows(&answer), Ok(vec![flow]));
    assert_eq!(flows(&Value::Object(Vec::new())), Ok(Vec::new()));
    let missing = json::parse(r#"{"workflows":[{"name":"x","document":"d"}]}"#).unwrap();
    assert!(flows(&missing).unwrap_err().contains("flow"));
}
