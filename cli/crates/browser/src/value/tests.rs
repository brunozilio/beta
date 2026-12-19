use super::*;

#[test]
fn fields_are_set_replaced_and_taken() {
    let mut value = object(vec![("a", number(1.0))]);
    set(&mut value, "a", number(2.0));
    set(&mut value, "b", string("x"));
    assert_eq!(value.to_json(), r#"{"a":2,"b":"x"}"#);
    assert_eq!(take(&mut value, "b"), Some(string("x")));
    assert_eq!(take(&mut value, "b"), None);
    assert_eq!(whole(&value, "a"), Some(2));
}

#[test]
fn a_text_result_reads_back_as_its_text() {
    let result = text_result("hi", true);
    assert_eq!(texts(&result), "hi");
    assert!(is_true(&result, "isError"));
}
