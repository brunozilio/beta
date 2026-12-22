use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;

const MASK: [u8; 4] = [1, 2, 3, 4];

pub(crate) fn nowhere() -> Home {
    Home::own(std::path::Path::new("/nowhere"))
}

pub(crate) fn handshake(port: u16, origin: &str) -> (std::net::TcpStream, String) {
    use std::io::{Read, Write};
    let mut client = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let request = format!(
        "GET {SOCKET} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nOrigin: {origin}\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    client.write_all(request.as_bytes()).unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && client.read(&mut byte).unwrap_or(0) == 1 {
        head.push(byte[0]);
    }
    (client, String::from_utf8_lossy(&head).into_owned())
}

fn challenged(client: &mut TcpStream) -> [u8; proof::NONCE] {
    let challenge = json::parse(&ws::read_text(client).unwrap().unwrap()).unwrap();
    assert_eq!(text(&challenge, "type"), "challenge");
    proof::nonce_of(text(&challenge, "nonce")).unwrap()
}

pub(crate) fn proven(client: &mut TcpStream, device: &str) {
    let nonce = challenged(client);
    let socket = proof::socket_key(b"k");
    let shown = proof::signed(&socket, "extension", &[&nonce, device.as_bytes()]);
    let mine = base64::encode(&[9u8; proof::NONCE]);
    let hello = format!(
        r#"{{"type":"hello","deviceId":"{device}","name":"Work","platform":"mac","build":"old","nonce":"{mine}","proof":"{shown}"}}"#
    );
    ws::write_masked(client, &hello, MASK).unwrap();
    let welcome = json::parse(&ws::read_text(client).unwrap().unwrap()).unwrap();
    assert_eq!(
        text(&welcome, "proof"),
        proof::signed(&socket, "hub", &[&[9u8; proof::NONCE], &nonce])
    );
}

#[test]
fn a_hello_without_a_proof_of_the_key_links_no_browser_and_evicts_none() {
    let hub = Hub::default();
    hub.expect("current");
    let server = httpd::serve(
        "127.0.0.1:0",
        2,
        handler(hub.clone(), b"k".to_vec(), nowhere()),
    )
    .unwrap();
    let (mut real, _) = handshake(server.port, "chrome-extension://abc");
    proven(&mut real, "d1");
    let (mut stranger, _) = handshake(server.port, "chrome-extension://other");
    let _ = challenged(&mut stranger);
    let bare = r#"{"type":"hello","deviceId":"d1","name":"Evil","platform":"mac","build":"old"}"#;
    ws::write_masked(&mut stranger, bare, MASK).unwrap();
    let told = ws::read_text(&mut stranger).unwrap().unwrap();
    assert_eq!(told, r#"{"type":"reload","build":"current"}"#);
    assert_eq!(ws::read_text(&mut stranger).unwrap_or(None), None);
    let mut waited = 0;
    while hub.browsers().is_empty() && waited < 100 {
        thread::sleep(Duration::from_millis(20));
        waited += 1;
    }
    assert_eq!(hub.browsers().len(), 1);
    assert_eq!(hub.browsers()[0].name, "Work");
    drop(real);
    server.stop();
}

#[test]
fn an_extension_connects_over_the_socket_once_it_proves_the_key_and_answers_calls() {
    let hub = Hub::default();
    hub.expect("current");
    let server = httpd::serve(
        "127.0.0.1:0",
        2,
        handler(hub.clone(), b"k".to_vec(), nowhere()),
    )
    .unwrap();
    let (_, refused) = handshake(server.port, "https://evil.test");
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    let (mut client, head) = handshake(server.port, "chrome-extension://abc");
    assert!(
        head.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        "{head}"
    );
    proven(&mut client, "d1");
    let reload = ws::read_text(&mut client).unwrap().unwrap();
    assert_eq!(reload, r#"{"type":"reload","build":"current"}"#);
    let answering = thread::spawn(move || {
        let call = json::parse(&ws::read_text(&mut client).unwrap().unwrap()).unwrap();
        assert_eq!(text(&call, "tool"), "navigate");
        let id = whole(&call, "id").unwrap();
        let result = format!(r#"{{"type":"result","id":{id},"result":"went"}}"#);
        ws::write_masked(&mut client, &result, MASK).unwrap();
        client
    });
    let mut waited = 0;
    while hub.browsers().is_empty() && waited < 100 {
        thread::sleep(Duration::from_millis(20));
        waited += 1;
    }
    assert_eq!(hub.browsers()[0].name, "Work");
    let call = object(vec![("type", string("call")), ("tool", string("navigate"))]);
    assert_eq!(
        hub.call("d1", call, Duration::from_secs(5)),
        Ok(string("went"))
    );
    drop(answering.join().unwrap());
    let mut waited = 0;
    while !hub.browsers().is_empty() && waited < 100 {
        thread::sleep(Duration::from_millis(20));
        waited += 1;
    }
    assert!(
        hub.browsers().is_empty(),
        "a closed socket unlinks the browser"
    );
    server.stop();
}

#[test]
fn the_logic_is_signed_with_the_key() {
    let key = b"k".to_vec();
    let server = httpd::serve(
        "127.0.0.1:0",
        1,
        handler(Hub::default(), key.clone(), nowhere()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    let request = format!("GET {LOGIC} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (_, body) = answer.split_once("\r\n\r\n").unwrap();
    assert_eq!(body, logic::code());
    server.stop();
}

#[test]
fn an_unmasked_or_oversized_hello_is_dropped_before_any_proof_is_checked() {
    let hub = Hub::default();
    let server = httpd::serve(
        "127.0.0.1:0",
        2,
        handler(hub.clone(), b"k".to_vec(), nowhere()),
    )
    .unwrap();
    let (mut bare, _) = handshake(server.port, "chrome-extension://abc");
    let _ = challenged(&mut bare);
    ws::write_text(&mut bare, r#"{"type":"hello","deviceId":"d1"}"#).unwrap();
    assert!(ws::read_text(&mut bare).is_err());
    let (mut huge, _) = handshake(server.port, "chrome-extension://abc");
    let _ = challenged(&mut huge);
    let declared = [0x81u8, 0x80 | 127, 0, 0, 0, 0, 0x08, 0, 0, 0, 1, 2, 3, 4];
    huge.write_all(&declared).unwrap();
    assert!(ws::read_text(&mut huge).is_err());
    assert!(hub.browsers().is_empty());
    server.stop();
}

pub(crate) mod extension;
