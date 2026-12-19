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
    let linked = hub.link(
        BrowserInfo::from_json(&json::parse(r#"{"deviceId":"a"}"#).unwrap()).unwrap(),
        outbox,
    );
    let answering = hub.clone();
    let worker = thread::spawn(move || {
        let sent = json::parse(&inbox.recv().unwrap()).unwrap();
        let id = whole(&sent, "id").unwrap();
        receive(
            &answering,
            linked,
            &format!(r#"{{"type":"result","id":{id},"error":"boom"}}"#),
        );
    });
    let call = object(vec![("type", string("call"))]);
    let answer = hub.call("a", call, Duration::from_secs(5));
    worker.join().unwrap();
    assert_eq!(answer, Err("boom".to_string()));
}

const KEY: [u8; 32] = [3u8; 32];

fn hello(key: &[u8; 32], nonce: &[u8; NONCE], device: &str) -> Value {
    object(vec![
        ("type", string("hello")),
        ("deviceId", string(device)),
        ("nonce", string(base64::encode(&[5u8; NONCE]))),
        (
            "proof",
            string(proof::signed(key, "extension", &[nonce, device.as_bytes()])),
        ),
    ])
}

#[test]
fn a_hello_is_welcomed_only_with_a_proof_of_the_install_key_over_this_nonce() {
    let nonce = [1u8; NONCE];
    let welcomed = welcome(&KEY, &nonce, &hello(&KEY, &nonce, "a")).unwrap();
    let expected = proof::signed(&KEY, "hub", &[&[5u8; NONCE], &nonce]);
    assert_eq!(
        text(&json::parse(&welcomed).unwrap(), "proof"),
        expected.as_str()
    );
    let bare = json::parse(r#"{"type":"hello","deviceId":"a"}"#).unwrap();
    assert_eq!(welcome(&KEY, &nonce, &bare), None);
    assert_eq!(welcome(&KEY, &nonce, &hello(&[4u8; 32], &nonce, "a")), None);
    assert_eq!(
        welcome(&KEY, &nonce, &hello(&KEY, &[2u8; NONCE], "a")),
        None
    );
    let mut other = hello(&KEY, &nonce, "a");
    crate::value::set(&mut other, "deviceId", string("b"));
    assert_eq!(welcome(&KEY, &nonce, &other), None);
}

#[test]
fn a_connection_another_one_replaced_is_no_longer_heard() {
    let hub = Hub::default();
    let (first, _kept) = channel();
    let (second, inbox) = channel();
    let info = || BrowserInfo::from_json(&json::parse(r#"{"deviceId":"a"}"#).unwrap()).unwrap();
    let old = hub.link(info(), first);
    let new = hub.link(info(), second);
    receive(&hub, old, r#"{"type":"rename","name":"Taken over"}"#);
    assert_eq!(hub.browsers()[0].name, "Chrome");
    receive(&hub, new, r#"{"type":"rename","name":"Work"}"#);
    assert_eq!(hub.browsers()[0].name, "Work");
    drop(inbox);
}
