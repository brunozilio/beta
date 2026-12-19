use super::{Declared, taken};
use json::Value;

fn declared() -> Declared {
    Declared {
        name: "ServiceMap".into(),
        description: "Maps the services".into(),
        schema: json::parse(r#"{"type":"object","properties":{}}"#).unwrap(),
        read_only: true,
        edits: false,
        skill: Some("init".into()),
        main_only: true,
    }
}

#[test]
fn a_tool_declaration_crosses_the_wire_unchanged() {
    let answer = Value::Object(vec![("tools".into(), Value::Array(vec![declared().put()]))]);
    assert_eq!(taken(&answer).unwrap(), vec![declared()]);
}

#[test]
fn a_tool_whose_name_a_model_cannot_call_is_refused() {
    for name in ["", "9map", "service map", "a-b"] {
        let mut wrong = declared();
        wrong.name = name.into();
        assert!(Declared::take(&wrong.put()).is_err(), "{name}");
    }
}

#[test]
fn a_tool_without_a_schema_object_is_refused() {
    let mut wrong = declared().put();
    if let Value::Object(fields) = &mut wrong {
        fields.retain(|(key, _)| key != "schema");
    }
    let refused = Declared::take(&wrong).unwrap_err();
    assert!(refused.contains("schema"), "{refused}");
}
