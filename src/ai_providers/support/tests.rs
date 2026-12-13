use super::{email, text_field, text_value};
use crate::ai_providers::jv::parse;
use json::Value;

#[test]
fn a_text_value_is_the_trimmed_string_and_nothing_when_blank_or_not_a_string() {
    let value = parse(r#"{"name":"  Ada ","blank":"  ","count":3}"#).unwrap_or(Value::Null);
    assert_eq!(
        text_value(&Value::String(" x ".into())),
        Some("x".to_string())
    );
    assert_eq!(text_field(&value, "name"), Some("Ada".to_string()));
    assert_eq!(text_field(&value, "blank"), None);
    assert_eq!(text_field(&value, "count"), None);
    assert_eq!(text_field(&value, "missing"), None);
    assert_eq!(text_value(&value), None);
}

#[test]
fn an_email_is_trimmed_needs_an_at_sign_and_fits_the_mail_limit() {
    assert_eq!(email(" a@b.c "), Some("a@b.c".to_string()));
    assert_eq!(email("nobody"), None);
    assert_eq!(email(""), None);
    let long = format!("{}@b.c", "a".repeat(251));
    assert_eq!(email(&long), None);
    assert!(email(&long[1..]).is_some());
}
