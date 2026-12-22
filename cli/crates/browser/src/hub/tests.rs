use super::*;
use std::sync::mpsc::channel;
use std::time::Duration;

pub(super) fn info(device: &str) -> BrowserInfo {
    BrowserInfo {
        device_id: device.into(),
        name: format!("Chrome {device}"),
        platform: "mac".into(),
        version: "1".into(),
        build: String::new(),
    }
}

pub(super) fn sent(inbox: &std::sync::mpsc::Receiver<String>) -> Value {
    json::parse(&inbox.recv().unwrap()).unwrap()
}

#[test]
fn one_browser_is_used_without_asking_and_several_need_a_choice() {
    let hub = Hub::default();
    assert_eq!(hub.resolve("s"), Resolved::NoneConnected);
    let (a, _ra) = channel();
    let first = hub.link(info("a"), a);
    assert_eq!(hub.resolve("s"), Resolved::Browser("a".into()));
    let (b, _rb) = channel();
    hub.link(info("b"), b);
    assert!(matches!(hub.resolve("s"), Resolved::Several(list) if list.len() == 2));
    assert!(hub.choose("s", "b"));
    assert_eq!(hub.resolve("s"), Resolved::Browser("b".into()));
    assert!(matches!(hub.resolve("other"), Resolved::Several(_)));
    hub.unlink(first);
    assert_eq!(hub.resolve("other"), Resolved::Browser("b".into()));
    assert!(!hub.choose("s", "gone"));
}

#[test]
fn a_reconnecting_browser_replaces_its_old_link_and_builds_are_checked() {
    let hub = Hub::default();
    let (a, _ra) = channel();
    hub.link(info("a"), a);
    let (again, _rb) = channel();
    hub.link(info("a"), again);
    assert_eq!(hub.browsers().len(), 1);
    assert_eq!(hub.outdated("old"), None);
    hub.expect("new");
    assert_eq!(hub.outdated("new"), None);
    assert_eq!(hub.outdated("old"), Some("new".to_string()));
}

#[test]
fn dropping_all_browsers_closes_their_sockets_and_fails_their_calls() {
    let hub = Hub::default();
    let (outbox, inbox) = channel();
    hub.link(info("a"), outbox);
    let calling = hub.clone();
    let worker = std::thread::spawn(move || {
        let call = object(vec![("type", string("call"))]);
        calling.call("a", call, Duration::from_secs(5))
    });
    let _ = sent(&inbox);
    hub.drop_all();
    assert_eq!(worker.join().unwrap(), Err(DISCONNECTED.to_string()));
    assert_eq!(inbox.recv().unwrap(), CLOSE);
    assert!(hub.browsers().is_empty());
}
