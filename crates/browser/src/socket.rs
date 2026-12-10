use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use json::Value;

use crate::hub::{BrowserInfo, CLOSE, Hub};
use crate::value::{object, string, text, whole};

const HELLO_WAIT: Duration = Duration::from_secs(10);
const KEEP_ALIVE: Duration = Duration::from_secs(20);
const TICK: Duration = Duration::from_millis(500);

pub fn serve(hub: Hub, socket: TcpStream) {
    let Some((info, build)) = hello(&socket) else {
        let _ = socket.shutdown(Shutdown::Both);
        return;
    };
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    if let Some(expected) = hub.outdated(&build) {
        let reload = object(vec![
            ("type", string("reload")),
            ("build", string(expected)),
        ]);
        let _ = outbox.send(reload.to_json());
    }
    let device = info.device_id.clone();
    let connection = hub.link(info, outbox.clone());
    let closed = Arc::new(AtomicBool::new(false));
    thread::spawn(move || write(writer, inbox));
    let pinging = Arc::clone(&closed);
    thread::spawn(move || ping(&outbox, &pinging));
    let mut reader = &socket;
    while let Ok(Some(message)) = ws::read_text(&mut reader) {
        receive(&hub, &device, &message);
    }
    closed.store(true, Ordering::SeqCst);
    hub.unlink(connection);
    let _ = socket.shutdown(Shutdown::Both);
}

fn hello(socket: &TcpStream) -> Option<(BrowserInfo, String)> {
    socket.set_read_timeout(Some(HELLO_WAIT)).ok()?;
    let mut reader = socket;
    let first = ws::read_text(&mut reader).ok()??;
    socket.set_read_timeout(None).ok()?;
    let hello = json::parse(&first).ok()?;
    parse_hello(&hello)
}

pub fn parse_hello(hello: &Value) -> Option<(BrowserInfo, String)> {
    if text(hello, "type") != "hello" {
        return None;
    }
    let info = BrowserInfo::from_json(hello)?;
    Some((info, text(hello, "build").to_string()))
}

fn write(mut socket: TcpStream, inbox: Receiver<String>) {
    for message in inbox {
        if message == CLOSE || ws::write_text(&mut socket, &message).is_err() {
            break;
        }
    }
    let _ = ws::write_close(&mut socket);
    let _ = socket.shutdown(Shutdown::Both);
}

fn ping(outbox: &Sender<String>, closed: &AtomicBool) {
    let message = object(vec![("type", string("ping"))]).to_json();
    let mut waited = Duration::ZERO;
    while !closed.load(Ordering::SeqCst) {
        thread::sleep(TICK);
        waited += TICK;
        if waited < KEEP_ALIVE {
            continue;
        }
        waited = Duration::ZERO;
        if outbox.send(message.clone()).is_err() {
            return;
        }
    }
}

pub fn receive(hub: &Hub, device: &str, message: &str) {
    let Ok(message) = json::parse(message) else {
        return;
    };
    let id = whole(&message, "id").unwrap_or(0);
    match text(&message, "type") {
        "result" => hub.answer(device, id, result(&message)),
        "paired" => hub.paired(id, device, text(&message, "name")),
        "rename" => hub.rename(device, text(&message, "name")),
        _ => {}
    }
}

fn result(message: &Value) -> Result<Value, String> {
    if let Some(error) = message.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(message.get("result").cloned().unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests {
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
}
