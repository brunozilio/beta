use super::*;
use crate::host::handler;
use crate::host::serve::tests::{handshake, nowhere, proven};
use crate::hub::Hub;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn a_socket_reaches_a_hub_another_program_hosts_and_ends_with_it() {
    let hub = Hub::default();
    let hosting = handler(hub.clone(), b"k".to_vec(), nowhere());
    let hosting = httpd::serve("127.0.0.1:0", 2, hosting).unwrap();
    let port = hosting.port;
    let site = httpd::serve(
        "127.0.0.1:0",
        2,
        Arc::new(move |request: &Request, responder: &mut Responder| {
            tunnel(port, request, responder)
        }),
    )
    .unwrap();
    let (mut client, head) = handshake(site.port, "chrome-extension://abc");
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    proven(&mut client, "d1");
    let mut waited = 0;
    while hub.browsers().is_empty() && waited < 100 {
        thread::sleep(Duration::from_millis(20));
        waited += 1;
    }
    assert_eq!(hub.browsers()[0].name, "Work");
    hub.drop_all();
    assert_eq!(ws::read_text(&mut client).unwrap_or(None), None);
    site.stop();
    hosting.stop();
}
