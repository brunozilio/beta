use super::{cut, holds, said, set, whole};
use crate::testing::parsed;
use json::Value;

#[test]
fn a_set_keeps_the_place_of_a_known_field_and_adds_a_new_one_at_the_end() {
    let mut value = parsed(r#"{"a":1,"b":2}"#);
    set(&mut value, "a", Value::Null);
    set(&mut value, "c", Value::Bool(true));
    assert_eq!(value.to_json(), r#"{"a":null,"b":2,"c":true}"#);
}

#[test]
fn values_read_as_the_page_means_them() {
    let value = parsed(r#"{"n":3,"s":"4","x":1.5,"e":"","t":"é…"}"#);
    assert_eq!(whole(&value, "n"), Some(3));
    assert_eq!(whole(&value, "s"), Some(4));
    assert_eq!(whole(&value, "x"), None);
    assert!(!holds(value.get("e")) && holds(value.get("t")) && !holds(None));
    assert_eq!(said(value.get("n")), "3");
    assert_eq!(cut("é…x", 2), "é…");
}
