use std::io::{self, Write};
use std::net::{Shutdown, TcpStream};
use std::thread;

use httpd::{Request, Responder};

use super::host;
use super::remote::Link;
use super::serve::{SOCKET, from_an_extension, serve_logic, upgrade};
use crate::home::Home;

pub fn relay(
    home: &Home,
    key: &[u8],
    (part, request): (&str, &Request),
    responder: &mut Responder,
) -> Result<(), String> {
    match (request.method.as_str(), part) {
        ("GET", "logic.js") => serve_logic(key, responder),
        ("GET", "socket") if !from_an_extension(request) => {
            responder.text(403, "only the browser extension connects here")
        }
        ("GET", "socket") => match host(home)? {
            Link::Local(hub) => upgrade((&hub, home), key, request, responder),
            Link::Remote { port, .. } => tunnel(port, request, responder),
        },
        _ => responder.text(404, "not found"),
    }
}

fn tunnel(port: u16, request: &Request, responder: &mut Responder) -> Result<(), String> {
    let failed = |error: io::Error| format!("cannot reach the browser link: {error}");
    let mut hub = TcpStream::connect(("127.0.0.1", port)).map_err(failed)?;
    let header = |name: &str| request.header(name).unwrap_or_default().to_string();
    let head = format!(
        "GET {SOCKET} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nOrigin: {}\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        header("origin"),
        header("sec-websocket-key"),
    );
    hub.write_all(head.as_bytes()).map_err(failed)?;
    let person = responder.take()?;
    let (from, to) = (
        hub.try_clone().map_err(failed)?,
        person.try_clone().map_err(failed)?,
    );
    thread::spawn(move || carry(from, to));
    thread::spawn(move || carry(person, hub));
    Ok(())
}

fn carry(mut from: TcpStream, mut to: TcpStream) {
    let _ = io::copy(&mut from, &mut to);
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}

#[cfg(test)]
mod tests;
