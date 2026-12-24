use super::{SCHEMA, only_looks};
use json::schema::Schema;

fn parsed(text: &str) -> json::Value {
    json::parse(text).unwrap()
}

#[test]
fn looking_waits_for_no_approval_and_acting_does() {
    assert!(only_looks(&parsed("{}")));
    assert!(only_looks(&parsed(
        r#"{"actions":[{"action":"wait","seconds":1}]}"#
    )));
    assert!(!only_looks(&parsed(
        r#"{"actions":[{"action":"wait","seconds":1},{"action":"key","keys":"Return"}]}"#
    )));
}

#[test]
fn the_schema_takes_a_list_of_known_actions() {
    let schema = Schema::Declared(Box::new(parsed(SCHEMA)));
    let click = parsed(r#"{"actions":[{"action":"click","x":1,"y":2}]}"#);
    assert!(schema.validate(&click).is_ok());
}
