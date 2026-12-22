use super::{Kind, may, must, schema};
use crate::catalog::tools;
use json::Value;

#[test]
fn a_schema_names_each_field_what_it_takes_and_which_are_needed() {
    let made = schema(&[
        must("column", Kind::Pick(&["done"]), "Where"),
        may("stop", Kind::Flag, "Stop first"),
    ]);
    assert_eq!(
        made.to_json(),
        r#"{"type":"object","properties":{"column":{"type":"string","enum":["done"],"description":"Where"},"stop":{"type":"boolean","description":"Stop first"}},"required":["column"],"additionalProperties":false}"#
    );
}

#[test]
fn a_field_takes_only_its_own_kind() {
    let text = Value::String("a".to_string());
    assert!(Kind::Text.fits(&text).is_ok());
    assert!(Kind::Whole.fits(&Value::Number(1.5)).is_err());
    assert!(Kind::Flag.fits(&text).is_err());
    assert!(Kind::Texts.fits(&Value::Array(vec![Value::Null])).is_err());
    assert_eq!(
        Kind::Pick(&["b", "c"]).fits(&text),
        Err("choose one of b, c".to_string())
    );
}

#[test]
fn every_shape_written_by_hand_is_an_object_that_parses() {
    for (_, tool) in tools() {
        for field in tool.fields {
            if let Kind::Shape(written) = field.kind {
                assert!(
                    matches!(json::parse(written), Ok(Value::Object(_))),
                    "{}",
                    field.name
                );
            }
        }
    }
}
