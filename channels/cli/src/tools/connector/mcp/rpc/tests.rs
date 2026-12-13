use super::*;

#[test]
fn an_answer_is_found_by_its_id_among_notifications_in_a_stream() {
    let stream = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{\"ok\":true}}\n";
    let found = answer(stream, 7).unwrap().unwrap();
    assert_eq!(found.get("ok"), Some(&Value::Bool(true)));
    assert!(answer(stream, 8).is_none());
    let refused = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32022,"message":"Unsupported protocol version"}}"#;
    let fault = answer(refused, 1).unwrap().unwrap_err();
    assert!(fault.modern() && fault.said().contains("Unsupported protocol version"));
}

#[test]
fn a_result_without_a_type_is_complete_and_extra_fields_replace_their_namesakes() {
    assert_eq!(result_type(&Value::Null), "complete");
    let task = json::parse(r#"{"resultType":"task"}"#).unwrap();
    assert_eq!(result_type(&task), "task");
    let params = json::parse(r#"{"name":"a","requestState":"old"}"#).unwrap();
    let next = with(&params, vec![("requestState", string("new"))]);
    assert_eq!(next.to_json(), r#"{"name":"a","requestState":"new"}"#);
}
