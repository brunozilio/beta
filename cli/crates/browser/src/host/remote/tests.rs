use super::*;
use crate::home::Home;
use crate::host::handler;
use crate::socket;
use crate::value::whole;
use std::sync::mpsc::channel;
use std::thread;

fn info(device: &str) -> BrowserInfo {
    BrowserInfo::from_json(&object(vec![("deviceId", string(device))])).unwrap()
}

#[test]
fn another_process_reaches_the_hub_through_the_rpc_route_with_the_key() {
    let hub = Hub::default();
    let key = b"0123456789abcdef0123456789abcdef".to_vec();
    let server = httpd::serve(
        "127.0.0.1:0",
        2,
        handler(
            hub.clone(),
            key.clone(),
            Home::own(std::path::Path::new("/nowhere")),
        ),
    )
    .unwrap();
    let (outbox, inbox) = channel();
    let linked = hub.link(info("a"), outbox);
    let answering = hub.clone();
    thread::spawn(move || {
        let sent = json::parse(&inbox.recv().unwrap()).unwrap();
        let reply = format!(
            r#"{{"type":"result","id":{},"result":"done"}}"#,
            whole(&sent, "id").unwrap()
        );
        socket::receive(&answering, linked, &reply);
    });
    let cancel = AtomicBool::new(false);
    let remote = Link::Remote {
        port: server.port,
        key: Arc::new(key),
    };
    assert_eq!(
        remote.resolve("s", &cancel),
        Ok(Resolved::Browser("a".into()))
    );
    assert_eq!(remote.browsers(&cancel).unwrap().len(), 1);
    assert_eq!(remote.choose("s", "a", &cancel), Ok(true));
    assert_eq!(remote.chosen("s", &cancel), Ok(Some("a".into())));
    let message = object(vec![("type", string("call"))]);
    assert_eq!(
        remote.call("a", message, Duration::from_secs(5), &cancel),
        Ok(string("done"))
    );
    let stranger = Link::Remote {
        port: server.port,
        key: Arc::new(b"wrong".to_vec()),
    };
    assert!(stranger.browsers(&cancel).is_err());
    server.stop();
}
