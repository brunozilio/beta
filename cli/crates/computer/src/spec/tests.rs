use super::{NAMES, declared, read_only};
use json::Value;

#[test]
fn every_tool_is_declared_once_in_order_with_an_object_schema() {
    let names: Vec<&str> = declared()
        .iter()
        .filter_map(|tool| tool.get("name").and_then(Value::as_str))
        .collect();
    assert_eq!(names, NAMES);
    for tool in declared() {
        let schema = tool.get("inputSchema").unwrap();
        assert_eq!(schema.get("type").and_then(Value::as_str), Some("object"));
    }
}

#[test]
fn only_looking_counts_as_reading_alone_or_in_a_batch() {
    let none = Value::Null;
    assert!(read_only("screenshot", &none) && read_only("zoom", &none));
    assert!(!read_only("wait", &none) && !read_only("read_clipboard", &none));
    let looks = r#"{"actions":[{"action":"screenshot"},{"action":"cursor_position"}]}"#;
    assert!(read_only("computer_batch", &json::parse(looks).unwrap()));
    let acts = r#"{"actions":[{"action":"screenshot"},{"action":"left_click"}]}"#;
    assert!(!read_only("computer_batch", &json::parse(acts).unwrap()));
}
