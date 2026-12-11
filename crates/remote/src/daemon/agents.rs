use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use json::Value;

use super::Launch;
use super::events::{Events, delivered};
use super::gate::Gate;
use super::router::Router;
use crate::files::same;
use crate::link::CLOSE;
use crate::value::{kind, number, object, string, text};

const FIRST_LINE_WAIT: Duration = Duration::from_secs(5);

pub struct Agents {
    pub router: Router,
    pub key: String,
    pub stop: Sender<()>,
    pub gate: Gate,
    pub launch: Launch,
    pub built: u64,
    pub events: Events,
}

pub fn listen(listener: TcpListener, agents: Arc<Agents>) {
    for socket in listener.incoming() {
        let Ok(socket) = socket else {
            continue;
        };
        let agents = Arc::clone(&agents);
        thread::spawn(move || serve(&agents, socket));
    }
}

fn reply(socket: &TcpStream, value: &Value) -> bool {
    let mut writer = socket;
    writeln!(writer, "{}", value.to_json()).is_ok()
}

fn serve(agents: &Agents, socket: TcpStream) {
    if socket.set_read_timeout(Some(FIRST_LINE_WAIT)).is_err() {
        return;
    }
    let Ok(reading) = socket.try_clone() else {
        return;
    };
    let mut lines = BufReader::new(reading).lines();
    let Some(Ok(first)) = lines.next() else {
        return;
    };
    let hello = json::parse(&first).unwrap_or(Value::Null);
    if kind(&hello) == "event" {
        reply(&socket, &delivered(&agents.events, &hello));
        return;
    }
    if !same(text(&hello, "key"), &agents.key) {
        reply(
            &socket,
            &object(vec![
                ("type", string("error")),
                ("text", string("wrong remote key")),
            ]),
        );
        return;
    }
    match kind(&hello) {
        "ping" => {
            let pong = object(vec![
                ("type", string("pong")),
                ("built", number(agents.built)),
            ]);
            reply(&socket, &pong);
        }
        "stop" => {
            reply(&socket, &object(vec![("type", string("stopping"))]));
            let _ = agents.stop.send(());
        }
        "phones" => {
            reply(&socket, &phones(&agents.gate, &hello));
        }
        "register" if socket.set_read_timeout(None).is_ok() => {
            session(agents, &socket, &hello, lines);
        }
        "view" if socket.set_read_timeout(None).is_ok() => {
            watching(agents, &socket, lines, true);
        }
        "phone" if socket.set_read_timeout(None).is_ok() => {
            watching(agents, &socket, lines, false);
        }
        _ => {}
    }
}

fn phones(gate: &Gate, hello: &Value) -> Value {
    let opened = if hello.get("on") == Some(&Value::Bool(true)) {
        gate.open().map(u64::from)
    } else {
        gate.close().map(|()| 0)
    };
    match opened {
        Ok(port) => object(vec![("type", string("phones")), ("port", number(port))]),
        Err(problem) => object(vec![("type", string("error")), ("text", string(problem))]),
    }
}

fn session(
    agents: &Agents,
    socket: &TcpStream,
    hello: &Value,
    lines: std::io::Lines<BufReader<TcpStream>>,
) {
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    if !reply(socket, &object(vec![("type", string("registered"))])) {
        return;
    }
    let (id, serial) = match agents.router.agent_register(hello, outbox) {
        Ok(registered) => registered,
        Err(problem) => {
            reply(
                socket,
                &object(vec![("type", string("error")), ("text", string(problem))]),
            );
            return;
        }
    };
    thread::spawn(move || write(writer, &inbox));
    for line in lines {
        let Ok(line) = line else {
            break;
        };
        if let Ok(message) = json::parse(&line) {
            agents.router.agent_said(&id, &message);
        }
    }
    agents.router.agent_unlink(&id, serial);
    let _ = socket.shutdown(Shutdown::Both);
}

fn watching(
    agents: &Agents,
    socket: &TcpStream,
    lines: std::io::Lines<BufReader<TcpStream>>,
    local: bool,
) {
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    let viewer = match local {
        true => agents.router.viewer_link(outbox),
        false => agents.router.phone_link(outbox),
    };
    thread::spawn(move || write(writer, &inbox));
    for line in lines {
        let Ok(line) = line else {
            break;
        };
        let Ok(body) = json::parse(&line) else {
            continue;
        };
        let Some(start) = agents.router.phone_said(viewer, &body) else {
            continue;
        };
        if let Err(problem) = (agents.launch)(&start) {
            let refused = object(vec![("type", string("error")), ("text", string(problem))]);
            agents.router.tell_phone(viewer, &refused);
        }
    }
    agents.router.phone_unlink(viewer);
    let _ = socket.shutdown(Shutdown::Both);
}

fn write(mut socket: TcpStream, inbox: &Receiver<String>) {
    for line in inbox {
        if line == CLOSE || writeln!(socket, "{line}").is_err() {
            break;
        }
    }
    let _ = socket.shutdown(Shutdown::Both);
}
