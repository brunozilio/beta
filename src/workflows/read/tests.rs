use super::*;
use crate::workflows::Kind;
use testkit::Memory;

pub(crate) const DOCUMENT_TEXT: &str = "---\nname: release\ndescription: Test and ship a change\nargument-hint: <version>\n---\nShips it.";

pub(crate) const FLOW_TEXT: &str = r#"{
  "version": 2,
  "start": "test",
  "nodes": [
    {"id": "test", "kind": "step", "next": "approve"},
    {"id": "approve", "kind": "signal", "name": "approved", "next": "ship"},
    {"id": "ship", "kind": "step"}
  ],
  "steps": {
    "test": {"run": "make check"},
    "ship": {"agent": "shipper", "prompt": "Ship {{input.args}}"}
  }
}"#;

pub(crate) fn kept(files: &Memory, folder: &str, flow: &str) {
    files
        .write(&format!("{folder}/{DOCUMENT}"), DOCUMENT_TEXT)
        .unwrap();
    files.write(&format!("{folder}/{FLOW}"), flow).unwrap();
}

#[test]
fn a_workflow_is_read_with_its_steps_and_a_definition_the_engine_takes() {
    let files = Memory::default();
    kept(&files, "/w/.agents/workflows/release", FLOW_TEXT);
    let workflow = read(&files, "/w/.agents/workflows/release").unwrap();
    assert_eq!(workflow.name, "release");
    assert_eq!(workflow.description, "Test and ship a change");
    assert_eq!(workflow.hint, "<version>");
    assert_eq!(workflow.notes, "Ships it.");
    assert_eq!(workflow.version, 2);
    assert_eq!(
        workflow.action("test").map(|action| &action.kind),
        Some(&Kind::Run("make check".to_string()))
    );
    let definition = &workflow.definition;
    assert_eq!(
        definition.get("name").and_then(Value::as_str),
        Some("release")
    );
    assert!(definition.get("steps").is_none());
    assert_eq!(
        definition.get("start").and_then(Value::as_str),
        Some("test")
    );
}

#[test]
fn a_workflow_without_a_version_starts_at_one() {
    let files = Memory::default();
    let flow = r#"{"start":"a","nodes":[{"id":"a","kind":"step"}],"steps":{"a":{"run":"true"}}}"#;
    kept(&files, "/w/release", flow);
    let workflow = read(&files, "/w/release").unwrap();
    assert_eq!(workflow.version, 1);
    assert_eq!(
        workflow.definition.get("version").and_then(Value::as_f64),
        Some(1.0)
    );
}

#[test]
fn a_step_node_without_an_entry_or_an_entry_without_a_node_is_refused() {
    let files = Memory::default();
    let missing = r#"{"start":"a","nodes":[{"id":"a","kind":"step"}],"steps":{}}"#;
    kept(&files, "/w/release", missing);
    assert!(
        read(&files, "/w/release")
            .unwrap_err()
            .contains("step node a")
    );
    let stray = r#"{"start":"a","nodes":[{"id":"a","kind":"step"}],"steps":{"a":{"run":"x"},"b":{"run":"y"}}}"#;
    kept(&files, "/w/release", stray);
    assert!(
        read(&files, "/w/release")
            .unwrap_err()
            .contains("`steps` has b")
    );
}

#[test]
fn a_bad_name_a_wrong_name_or_a_bad_version_is_refused() {
    let files = Memory::default();
    kept(&files, "/w/Release", FLOW_TEXT);
    assert!(
        read(&files, "/w/Release")
            .unwrap_err()
            .contains("cannot name")
    );
    kept(&files, "/w/other", FLOW_TEXT);
    assert!(
        read(&files, "/w/other")
            .unwrap_err()
            .contains("named other")
    );
    let named = r#"{"name":"x","start":"a","nodes":[],"steps":{}}"#;
    kept(&files, "/w/release", named);
    assert!(
        read(&files, "/w/release")
            .unwrap_err()
            .contains("names the workflow")
    );
    let versioned = r#"{"version":0,"start":"a","nodes":[],"steps":{}}"#;
    kept(&files, "/w/release", versioned);
    assert!(
        read(&files, "/w/release")
            .unwrap_err()
            .contains("whole number")
    );
}
