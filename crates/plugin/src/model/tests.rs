use super::{Model, put, taken};
use json::Value;

fn answer(models: Value) -> Value {
    Value::Object(vec![("models".to_string(), models)])
}

#[test]
fn model_roles_cross_the_wire_unchanged() {
    let offered = vec![Model::new("review", "the reviewers")];
    assert_eq!(taken(&answer(put(&offered))).unwrap(), offered);
}

#[test]
fn a_description_without_models_offers_none() {
    assert!(taken(&json::parse("{}").unwrap()).unwrap().is_empty());
}

#[test]
fn a_role_whose_name_is_not_a_setting_key_is_refused() {
    for name in ["Review", "re view", "9lives", "", &"a".repeat(33)] {
        let refused = taken(&answer(put(&[Model::new(name, "x")])));
        assert!(refused.is_err(), "{name}");
    }
}

#[test]
fn a_role_without_what_it_is_for_is_refused() {
    let refused = taken(&json::parse(r#"{"models":[{"name":"review"}]}"#).unwrap());
    assert!(refused.unwrap_err().contains("about"));
}
