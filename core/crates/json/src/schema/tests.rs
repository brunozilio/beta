use super::{Schema, optional, required};
use crate::parse;

#[test]
fn a_declared_schema_is_written_as_given_and_checks_required_keys() {
    let declared =
        parse(r#"{"type":"object","properties":{"a":{"type":"number"}},"required":["a"]}"#)
            .unwrap();
    let schema = Schema::Declared(Box::new(declared.clone()));
    assert_eq!(schema.to_json(), declared);
    assert!(schema.validate(&parse(r#"{"a":1.5}"#).unwrap()).is_ok());
    assert_eq!(
        schema.validate(&parse("{}").unwrap()).unwrap_err(),
        "a is required"
    );
    assert!(schema.validate(&parse("[]").unwrap()).is_err());
}

fn read_schema() -> Schema {
    Schema::Object(vec![
        required("path", Schema::String, "file path"),
        optional("limit", Schema::Integer, "max lines"),
    ])
}

#[test]
fn accepts_valid_arguments() {
    let value = parse(r#"{"path": "a.txt", "limit": 3}"#).unwrap();
    assert!(read_schema().validate(&value).is_ok());
}

#[test]
fn names_the_bad_or_missing_field() {
    let missing = parse("{}").unwrap();
    assert_eq!(
        read_schema().validate(&missing).unwrap_err(),
        "path is required"
    );
    let wrong = parse(r#"{"path": "a", "limit": 1.5}"#).unwrap();
    assert_eq!(
        read_schema().validate(&wrong).unwrap_err(),
        "limit: expected an integer"
    );
}

#[test]
fn list_checks_its_length_and_writes_the_bounds() {
    let list = Schema::List(Box::new(Schema::String), 2, 3);
    assert!(list.validate(&parse(r#"["a","b"]"#).unwrap()).is_ok());
    assert_eq!(
        list.validate(&parse(r#"["a","b","c","d"]"#).unwrap())
            .unwrap_err(),
        "has 4 items; give 2 to 3"
    );
    assert_eq!(
        list.validate(&parse(r#"["a",1]"#).unwrap()).unwrap_err(),
        "item 1: expected a string"
    );
    let json = list.to_json().to_json();
    assert!(json.contains(r#""minItems":2,"maxItems":3"#));
}

#[test]
fn writes_json_schema_with_required_list() {
    let json = read_schema().to_json().to_json();
    assert!(json.contains(r#""required":["path"]"#));
    assert!(json.contains(r#""limit":{"type":"integer","description":"max lines"}"#));
}

#[test]
fn a_boolean_or_an_integer_written_as_text_is_read_as_its_value() {
    let schema = Schema::Object(vec![
        optional("background", Schema::Boolean, ""),
        optional("timeout", Schema::Integer, ""),
        optional("flags", Schema::Array(Box::new(Schema::Boolean)), ""),
        optional("command", Schema::String, ""),
    ]);
    let given =
        parse(r#"{"background":"true","timeout":"30000","flags":["false",true],"command":"true"}"#)
            .unwrap();
    let fixed = schema.coerced(&given).unwrap();
    assert_eq!(
        fixed,
        parse(r#"{"background":true,"timeout":30000,"flags":[false,true],"command":"true"}"#)
            .unwrap()
    );
    assert!(schema.validate(&fixed).is_ok());
    assert!(schema.coerced(&fixed).is_none());
    let wrong = parse(r#"{"background":"yes"}"#).unwrap();
    assert!(schema.coerced(&wrong).is_none());
}
