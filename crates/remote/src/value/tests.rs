use super::*;

#[test]
fn only_whole_non_negative_numbers_are_ids() {
    let value = json::parse(r#"{"a":3,"b":-1,"c":1.5,"d":"4"}"#).unwrap();
    assert_eq!(whole(&value, "a"), Some(3));
    assert_eq!(whole(&value, "b"), None);
    assert_eq!(whole(&value, "c"), None);
    assert_eq!(whole(&value, "d"), None);
}
