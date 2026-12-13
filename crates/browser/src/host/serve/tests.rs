use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;

fn handshake(port: u16, origin: &str) -> (std::net::TcpStream, String) {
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

#[test]
fn an_extension_connects_over_the_socket_and_answers_calls() {
    let hub = Hub::default();
    hub.expect("current");
    let server = httpd::serve("127.0.0.1:0", 2, handler(hub.clone(), b"k".to_vec())).unwrap();
    let (_, refused) = handshake(server.port, "https://evil.test");
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    let (mut client, head) = handshake(server.port, "chrome-extension://abc");
    assert!(
        head.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        "{head}"
    );
    let hello = r#"{"type":"hello","deviceId":"d1","name":"Work","platform":"mac","build":"old"}"#;
    ws::write_text(&mut client, hello).unwrap();
    let reload = ws::read_text(&mut client).unwrap().unwrap();
    assert_eq!(reload, r#"{"type":"reload","build":"current"}"#);
    let answering = thread::spawn(move || {
        let call = json::parse(&ws::read_text(&mut client).unwrap().unwrap()).unwrap();
        assert_eq!(text(&call, "tool"), "navigate");
        let id = whole(&call, "id").unwrap();
        ws::write_text(
            &mut client,
            &format!(r#"{{"type":"result","id":{id},"result":"went"}}"#),
        )
        .unwrap();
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
    let server = httpd::serve("127.0.0.1:0", 1, handler(Hub::default(), key.clone())).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    let request = format!("GET {LOGIC} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (_, body) = answer.split_once("\r\n\r\n").unwrap();
    assert_eq!(body, logic::code());
    server.stop();
}
