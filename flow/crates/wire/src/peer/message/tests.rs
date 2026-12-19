use super::{Fault, answer_of, reply_of, request_of, whole};
use json::Value;

#[test]
fn only_whole_numbers_in_range_are_ids() {
    assert_eq!(whole(&Value::Number(7.0)), Some(7));
    assert_eq!(whole(&Value::Number(-1.0)), None);
    assert_eq!(whole(&Value::Number(1.5)), None);
    assert_eq!(whole(&Value::Number(1e300)), None);
    assert_eq!(whole(&Value::String("7".into())), None);
}

#[test]
fn a_reverse_request_names_the_call_it_belongs_to() {
    let request = request_of(3, "journal.read", Value::Null, Some(9));
    assert_eq!(
        request.to_json(),
        r#"{"id":3,"method":"journal.read","params":null,"within":9}"#
    );
}

#[test]
fn a_fault_crosses_the_wire_with_its_data() {
    let fault = Fault {
        message: "register the workflow first".into(),
        data: json::parse(r#"{"kind":"missing"}"#).unwrap(),
    };
    let back = answer_of(&reply_of(1, Err(fault.clone())));
    assert_eq!(back, Err(fault));
    assert_eq!(
        answer_of(&reply_of(2, Ok(Value::Bool(true)))),
        Ok(Value::Bool(true))
    );
}
