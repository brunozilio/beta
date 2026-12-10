use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use encoding::base64;
use json::Value;

use super::RPC;
use super::wire::{browsers_of, resolved_of};
use crate::hub::{BrowserInfo, Hub, Resolved};
use crate::value::{number, object, string};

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

fn unanswered(reply: Value) -> Result<Value, String> {
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(reply.get("ok").cloned().unwrap_or(Value::Null))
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
}
