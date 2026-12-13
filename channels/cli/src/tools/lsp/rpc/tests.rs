use super::*;
use crate::tools::lsp::testing::Wire;
use json::parse;
use testkit::Bench;

fn rpc(wire: &Wire) -> Rpc {
    Rpc::new(Box::new(wire.clone()))
}

#[test]
fn a_request_gets_the_answer_with_its_own_id_and_hears_the_notifications_before_it() {
    let wire = Wire::default();
    wire.says(r#"{"jsonrpc":"2.0","id":7,"result":"stale"}"#);
    wire.says(r#"{"jsonrpc":"2.0","method":"window/logMessage","params":{}}"#);
    wire.says(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#);
    let mut heard = Vec::new();
    let answer = rpc(&wire)
        .request(&Bench::default(), 1000, ("x/y", Value::Null), &mut |each| {
            heard.push(each.clone())
        })
        .unwrap();
    assert_eq!(answer, parse(r#"{"ok":true}"#).unwrap());
    assert_eq!(heard.len(), 1);
    assert_eq!(
        wire.sent()[0],
        r#"{"jsonrpc":"2.0","id":1,"method":"x/y","params":null}"#
    );
}

#[test]
fn a_question_from_the_server_is_answered_so_it_does_not_wait() {
    let wire = Wire::default();
    let asked = r#"{"jsonrpc":"2.0","id":"c1","method":"workspace/configuration","params":{"items":[{},{}]}}"#;
    wire.says(asked);
    wire.says(r#"{"jsonrpc":"2.0","id":1,"result":null}"#);
    rpc(&wire)
        .request(&Bench::default(), 1000, ("x", Value::Null), &mut |_| {})
        .unwrap();
    assert_eq!(
        wire.sent()[1],
        r#"{"jsonrpc":"2.0","id":"c1","result":[null,null]}"#
    );
}

#[test]
fn a_refusal_or_silence_is_an_error_that_names_the_request() {
    let wire = Wire::default();
    wire.says(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"unknown"}}"#);
    let mut rpc = rpc(&wire);
    let refused = rpc.request(&Bench::default(), 1000, ("a/b", Value::Null), &mut |_| {});
    assert_eq!(
        refused,
        Err(Failure::Refused(
            "the language server refused a/b: unknown".to_string()
        ))
    );
    let silent = rpc.request(&Bench::default(), 1000, ("c/d", Value::Null), &mut |_| {});
    assert_eq!(silent, Err(Failure::Silent));
}

#[test]
fn a_server_that_stopped_is_broken_and_a_dropped_one_is_shut_down() {
    let wire = Wire::default();
    wire.ends();
    let mut rpc = rpc(&wire);
    let broken = rpc.request(&Bench::default(), 1000, ("a", Value::Null), &mut |_| {});
    assert!(matches!(broken, Err(Failure::Broken(_))));
    drop(rpc);
    let sent = wire.sent();
    assert!(sent[1].contains(r#""method":"shutdown""#));
    assert!(sent[2].contains(r#""method":"exit""#));
}

#[test]
fn a_notification_carries_no_id() {
    let wire = Wire::default();
    rpc(&wire)
        .notify("initialized", parse("{}").unwrap())
        .unwrap();
    assert_eq!(
        wire.sent()[0],
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#
    );
}
