use super::*;

#[test]
fn a_hello_needs_a_device_id_and_gets_a_default_name() {
    let parse = |text: &str| parse_hello(&json::parse(text).unwrap());
    assert_eq!(parse(r#"{"type":"hello"}"#), None);
    assert_eq!(parse(r#"{"type":"other","deviceId":"a"}"#), None);
    let (info, build) =
        parse(r#"{"type":"hello","deviceId":"a","platform":"mac","build":"b1"}"#).unwrap();
    assert_eq!(
        (info.name.as_str(), info.platform.as_str(), build.as_str()),
        ("Chrome", "mac", "b1")
    );
}

#[test]
fn results_and_errors_reach_the_waiting_call() {
    let hub = Hub::default();
    let (outbox, inbox) = channel();
    hub.link(
        BrowserInfo::from_json(&json::parse(r#"{"deviceId":"a"}"#).unwrap()).unwrap(),
        outbox,
    );
    let answering = hub.clone();
    let worker = thread::spawn(move || {
        let sent = json::parse(&inbox.recv().unwrap()).unwrap();
        let id = whole(&sent, "id").unwrap();
        receive(
            &answering,
            "a",
            &format!(r#"{{"type":"result","id":{id},"error":"boom"}}"#),
        );
    });
    let call = object(vec![("type", string("call"))]);
    let answer = hub.call("a", call, Duration::from_secs(5));
    worker.join().unwrap();
    assert_eq!(answer, Err("boom".to_string()));
}
