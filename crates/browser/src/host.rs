use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use encoding::base64;
use encoding::hmac::hmac_sha256;
use httpd::{Handler, Request, Responder, Server};
use json::Value;

use crate::extension::{self, PORT};
use crate::hub::{self, BrowserInfo, Hub, Resolved};
use crate::value::{number, object, string, text, whole};
use crate::{logic, socket};

const WORKERS: usize = 8;
const SOCKET: &str = "/api/browser/socket";
const LOGIC: &str = "/api/browser/logic.js";
const RPC: &str = "/api/browser/hub";

const REMOTE_WAIT: Duration = Duration::from_secs(200);

fn post(port: u16, body: &str) -> Result<Vec<u8>, String> {
    let failed = |error: std::io::Error| error.to_string();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).map_err(failed)?;
    stream.set_read_timeout(Some(REMOTE_WAIT)).map_err(failed)?;
    let head = format!(
        "POST {RPC} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).map_err(failed)?;
    stream.write_all(body.as_bytes()).map_err(failed)?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).map_err(failed)?;
    let end = answer.windows(4).position(|window| window == b"\r\n\r\n");
    let start = end.ok_or("the answer has no body")? + 4;
    Ok(answer.split_off(start))
}

#[derive(Clone)]
pub enum Link {
    Local(Hub),
    Remote { port: u16, key: Arc<Vec<u8>> },
}

struct Hosted {
    hub: Hub,
    _server: Server,
}

static HOSTED: OnceLock<Hosted> = OnceLock::new();
static STARTING: Mutex<()> = Mutex::new(());

pub fn link() -> Result<Link, String> {
    if let Some(hosted) = HOSTED.get() {
        return Ok(Link::Local(hosted.hub.clone()));
    }
    let _guard = STARTING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(hosted) = HOSTED.get() {
        return Ok(Link::Local(hosted.hub.clone()));
    }
    let key = extension::secret()?;
    let hub = Hub::default();
    let installed = extension::install(&extension::folder()?, PORT, &key)?;
    hub.expect(&installed.build);
    match httpd::serve(
        &format!("127.0.0.1:{PORT}"),
        WORKERS,
        handler(hub.clone(), key.clone()),
    ) {
        Ok(server) => {
            let _ = HOSTED.set(Hosted {
                hub: hub.clone(),
                _server: server,
            });
            Ok(Link::Local(hub))
        }
        Err(_) => Ok(Link::Remote {
            port: PORT,
            key: Arc::new(key),
        }),
    }
}

static OFFERED: AtomicBool = AtomicBool::new(false);

pub fn start() {
    OFFERED.store(true, Ordering::SeqCst);
    let _ = link();
}

pub fn offered() -> bool {
    OFFERED.load(Ordering::SeqCst)
}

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

fn unanswered(reply: Value) -> Result<Value, String> {
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(reply.get("ok").cloned().unwrap_or(Value::Null))
}

fn browsers_json(browsers: &[BrowserInfo]) -> Value {
    Value::Array(browsers.iter().map(BrowserInfo::to_json).collect())
}

fn browsers_of(value: &Value) -> Vec<BrowserInfo> {
    value
        .as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(BrowserInfo::from_json)
        .collect()
}

fn resolved_json(resolved: &Resolved) -> Value {
    match resolved {
        Resolved::Browser(device) => object(vec![("browser", string(device))]),
        Resolved::NoneConnected => object(vec![]),
        Resolved::Several(browsers) => object(vec![("several", browsers_json(browsers))]),
    }
}

fn resolved_of(value: &Value) -> Resolved {
    if let Some(device) = value.get("browser").and_then(Value::as_str) {
        return Resolved::Browser(device.to_string());
    }
    match value.get("several") {
        Some(several) => Resolved::Several(browsers_of(several)),
        None => Resolved::NoneConnected,
    }
}

impl Link {
    pub fn browsers(&self, cancel: &AtomicBool) -> Result<Vec<BrowserInfo>, String> {
        match self {
            Link::Local(hub) => Ok(hub.browsers()),
            Link::Remote { .. } => Ok(browsers_of(&self.remote("browsers", vec![], cancel)?)),
        }
    }

    pub fn resolve(&self, session: &str, cancel: &AtomicBool) -> Result<Resolved, String> {
        match self {
            Link::Local(hub) => Ok(hub.resolve(session)),
            Link::Remote { .. } => {
                let fields = vec![("session", string(session))];
                Ok(resolved_of(&self.remote("resolve", fields, cancel)?))
            }
        }
    }

    pub fn chosen(&self, session: &str, cancel: &AtomicBool) -> Result<Option<String>, String> {
        match self {
            Link::Local(hub) => Ok(hub.chosen(session)),
            Link::Remote { .. } => {
                let fields = vec![("session", string(session))];
                Ok(self
                    .remote("chosen", fields, cancel)?
                    .as_str()
                    .map(str::to_string))
            }
        }
    }

    pub fn choose(&self, session: &str, device: &str, cancel: &AtomicBool) -> Result<bool, String> {
        match self {
            Link::Local(hub) => Ok(hub.choose(session, device)),
            Link::Remote { .. } => {
                let fields = vec![("session", string(session)), ("device", string(device))];
                Ok(self.remote("choose", fields, cancel)? == Value::Bool(true))
            }
        }
    }

    pub fn pair(
        &self,
        session: &str,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> Result<BrowserInfo, String> {
        match self {
            Link::Local(hub) => hub.pair(session, wait),
            Link::Remote { .. } => {
                let fields = vec![
                    ("session", string(session)),
                    ("wait", number(wait.as_secs() as f64)),
                ];
                let paired = unanswered(self.remote("pair", fields, cancel)?)?;
                BrowserInfo::from_json(&paired).ok_or_else(|| crate::hub::DISCONNECTED.to_string())
            }
        }
    }

    pub fn call(
        &self,
        device: &str,
        message: Value,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> Result<Value, String> {
        match self {
            Link::Local(hub) => hub.call(device, message, wait),
            Link::Remote { .. } => {
                let fields = vec![
                    ("device", string(device)),
                    ("message", message),
                    ("wait", number(wait.as_secs() as f64)),
                ];
                unanswered(self.remote("call", fields, cancel)?)
            }
        }
    }

    pub fn drop_all(&self, cancel: &AtomicBool) -> Result<(), String> {
        match self {
            Link::Local(hub) => {
                hub.drop_all();
                Ok(())
            }
            Link::Remote { .. } => unanswered(self.remote("drop", vec![], cancel)?).map(|_| ()),
        }
    }

    fn remote(
        &self,
        op: &str,
        mut fields: Vec<(&str, Value)>,
        cancel: &AtomicBool,
    ) -> Result<Value, String> {
        let Link::Remote { port, key } = self else {
            return Err("not a remote browser hub".to_string());
        };
        fields.push(("op", string(op)));
        fields.push(("key", string(base64::encode(key))));
        if cancel.load(Ordering::SeqCst) {
            return Err("the call was cancelled".to_string());
        }
        let body = post(*port, &object(fields).to_json()).map_err(|e| {
            format!(
                "cannot reach the {} session that hosts the browser link: {e}. Try again.",
                sys::brand::title()
            )
        })?;
        json::parse(&String::from_utf8_lossy(&body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn info(device: &str) -> BrowserInfo {
        BrowserInfo::from_json(&object(vec![("deviceId", string(device))])).unwrap()
    }

    #[test]
    fn another_process_reaches_the_hub_through_the_rpc_route_with_the_key() {
        let hub = Hub::default();
        let key = b"0123456789abcdef0123456789abcdef".to_vec();
        let server = httpd::serve("127.0.0.1:0", 2, handler(hub.clone(), key.clone())).unwrap();
        let (outbox, inbox) = channel();
        hub.link(info("a"), outbox);
        let answering = hub.clone();
        thread::spawn(move || {
            let sent = json::parse(&inbox.recv().unwrap()).unwrap();
            let reply = format!(
                r#"{{"type":"result","id":{},"result":"done"}}"#,
                whole(&sent, "id").unwrap()
            );
            socket::receive(&answering, "a", &reply);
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
