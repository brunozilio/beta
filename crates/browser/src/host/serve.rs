use std::sync::Arc;
use std::thread;
use std::time::Duration;

use encoding::base64;
use encoding::hmac::hmac_sha256;
use httpd::{Handler, Request, Responder};
use json::Value;

use super::RPC;
use super::wire::{browsers_json, resolved_json};
use crate::extension;
use crate::hub::{self, Hub};
use crate::value::{object, string, text, whole};
use crate::{logic, socket};

const SOCKET: &str = "/api/browser/socket";
const LOGIC: &str = "/api/browser/logic.js";

pub fn handler(hub: Hub, key: Vec<u8>) -> Handler {
    Arc::new(move |request: &Request, responder: &mut Responder| {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", SOCKET) => upgrade(&hub, request, responder),
            ("GET", LOGIC) => serve_logic(&key, responder),
            ("POST", RPC) => serve_rpc(&hub, &key, request, responder),
            _ => responder.text(404, "not found"),
        }
    })
}

fn upgrade(hub: &Hub, request: &Request, responder: &mut Responder) -> Result<(), String> {
    let from_extension = request
        .header("origin")
        .is_some_and(|origin| origin.starts_with("chrome-extension://"));
    if !from_extension {
        return responder.text(403, "only the browser extension connects here");
    }
    if extension::paused() {
        return responder.text(403, &hub::paused());
    }
    let Some(asked) = request.header("sec-websocket-key") else {
        return responder.text(400, "send a WebSocket upgrade");
    };
    let accept = ws::accept_key(asked);
    let headers = [
        ("Upgrade", "websocket"),
        ("Connection", "Upgrade"),
        ("Sec-WebSocket-Accept", accept.as_str()),
    ];
    let socket = responder.upgrade(&headers)?;
    let hub = hub.clone();
    thread::spawn(move || socket::serve(hub, socket));
    Ok(())
}

fn serve_logic(key: &[u8], responder: &mut Responder) -> Result<(), String> {
    let code = logic::code();
    let signature = base64::encode(&hmac_sha256(key, code.as_bytes()));
    let headers = [
        ("Content-Type", "text/javascript; charset=utf-8"),
        ("Cache-Control", "no-store"),
        ("x-logic-signature", signature.as_str()),
    ];
    responder.send(200, &headers, code.as_bytes())
}

fn serve_rpc(
    hub: &Hub,
    key: &[u8],
    request: &Request,
    responder: &mut Responder,
) -> Result<(), String> {
    let asked = String::from_utf8_lossy(&request.body);
    let Ok(asked) = json::parse(&asked) else {
        return responder.text(400, "send a JSON body");
    };
    if !same(
        text(&asked, "key").as_bytes(),
        base64::encode(key).as_bytes(),
    ) {
        return responder.text(403, "wrong key");
    }
    let answer = local_op(hub, &asked);
    let json = [("Content-Type", "application/json")];
    responder.send(200, &json, answer.to_json().as_bytes())
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn local_op(hub: &Hub, asked: &Value) -> Value {
    let session = text(asked, "session");
    let wait = Duration::from_secs(whole(asked, "wait").unwrap_or(150));
    match text(asked, "op") {
        "browsers" => browsers_json(&hub.browsers()),
        "resolve" => resolved_json(&hub.resolve(session)),
        "drop" => {
            hub.drop_all();
            Value::Null
        }
        "chosen" => hub.chosen(session).map_or(Value::Null, string),
        "choose" => Value::Bool(hub.choose(session, text(asked, "device"))),
        "pair" => answered(hub.pair(session, wait).map(|info| info.to_json())),
        "call" => {
            let message = asked.get("message").cloned().unwrap_or(Value::Null);
            answered(hub.call(text(asked, "device"), message, wait))
        }
        other => answered(Err(format!(
            "unknown browser hub op {other}; update {}",
            sys::brand::name()
        ))),
    }
}

fn answered(result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => object(vec![("ok", value)]),
        Err(error) => object(vec![("error", string(error))]),
    }
}

#[cfg(test)]
mod tests {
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
        let hello =
            r#"{"type":"hello","deviceId":"d1","name":"Work","platform":"mac","build":"old"}"#;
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
}
