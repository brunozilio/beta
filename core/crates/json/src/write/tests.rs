use crate::Value;

#[test]
fn writes_escaped_strings() {
    let value = Value::String("a\"b\\\n\u{1}".to_string());
    assert_eq!(value.to_json(), r#""a\"b\\\n\u0001""#);
}

#[test]
fn an_indented_value_puts_each_entry_on_its_own_line() {
    let value = crate::parse(r#"{"cells":[{"id":"a","source":[]}],"n":1}"#).unwrap();
    assert_eq!(
        value.to_indented(1),
        "{\n \"cells\": [\n  {\n   \"id\": \"a\",\n   \"source\": []\n  }\n ],\n \"n\": 1\n}"
    );
}
