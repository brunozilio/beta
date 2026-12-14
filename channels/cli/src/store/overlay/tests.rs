use super::Overlaid;
use crate::store::{Store, kept};
use json::Value;
use testkit::Memory;

fn given(pairs: &[(&str, &str)]) -> Vec<(String, Value)> {
    let parsed = pairs
        .iter()
        .map(|(key, value)| (key.to_string(), json::parse(value).unwrap()));
    parsed.collect()
}

#[test]
fn the_given_values_are_read_over_the_file_and_never_written_to_it() {
    let files = Memory::default();
    let shelf = kept(&files, "/home");
    shelf
        .save_config(&json::parse(r#"{"model":"lines:m1","advisor":true}"#).unwrap())
        .unwrap();
    let store = Overlaid {
        store: &shelf,
        given: given(&[("advisor", "false"), ("reminders", r#"{"verify":false}"#)]),
    };
    let read = store.config().unwrap().unwrap();
    assert_eq!(read.get("advisor"), Some(&Value::Bool(false)));
    assert_eq!(read.get("model").and_then(Value::as_str), Some("lines:m1"));
    let mut changed = read.as_object().unwrap().to_vec();
    changed.retain(|(key, _)| key != "model");
    changed.push(("model".to_string(), Value::String("lines:m2".to_string())));
    store.save_config(&Value::Object(changed)).unwrap();
    let written = shelf.config().unwrap().unwrap();
    assert_eq!(written.get("advisor"), Some(&Value::Bool(true)));
    assert_eq!(written.get("reminders"), None);
    assert_eq!(
        written.get("model").and_then(Value::as_str),
        Some("lines:m2")
    );
}

#[test]
fn with_nothing_given_the_store_is_read_and_written_as_it_is() {
    let files = Memory::default();
    let shelf = kept(&files, "/home");
    let store = Overlaid {
        store: &shelf,
        given: Vec::new(),
    };
    assert_eq!(store.config(), Ok(None));
    store
        .save_config(&json::parse(r#"{"suggest":true}"#).unwrap())
        .unwrap();
    let saved = shelf.config().unwrap().unwrap().to_json();
    assert!(saved.contains(r#""suggest":true"#));
}
