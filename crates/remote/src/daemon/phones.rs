use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use httpd::{Handler, Request, Responder};

use super::Launch;
use super::router::Router;
use crate::address::query;
use crate::files::same;
use crate::link::CLOSE;
use crate::value::{object, string};

const SOCKET: &str = "/remote";
const LONGEST_FRAME: usize = 1_000_000;

pub fn handler(router: Router, key: String, launch: Launch) -> Handler {
    Arc::new(move |request: &Request, responder: &mut Responder| {
        if request.method != "GET" || request.path != SOCKET {
            return responder.text(404, "not found");
        }
        let given = query(&request.query, "key").unwrap_or("");
        if !same(given, &key) {
            return responder.text(401, "wrong key; scan the QR code again");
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
        let (router, launch) = (router.clone(), Arc::clone(&launch));
        thread::spawn(move || serve(&router, &launch, socket));
        Ok(())
    })
}

fn serve(router: &Router, launch: &Launch, socket: TcpStream) {
    let Ok(writer) = socket.try_clone() else {
        return;
    };
    let (outbox, inbox) = channel();
    let phone = router.phone_link(outbox);
    thread::spawn(move || write(writer, &inbox));
    let mut reader = &socket;
    while let Ok(Some(message)) = ws::read_text(&mut reader) {
        if message.len() > LONGEST_FRAME {
            break;
        }
        let Ok(body) = json::parse(&message) else {
            continue;
        };
        let Some(start) = router.phone_said(phone, &body) else {
            continue;
        };
        if let Err(problem) = launch(&start.workspace, &start.ticket) {
            let refused = object(vec![("type", string("error")), ("text", string(problem))]);
            router.tell_phone(start.phone, &refused);
        }
    }
    router.phone_unlink(phone);
    let _ = socket.shutdown(Shutdown::Both);
}

fn write(mut socket: TcpStream, inbox: &Receiver<String>) {
    for message in inbox {
        if message == CLOSE || ws::write_text(&mut socket, &message).is_err() {
            break;
        }
    }
    let _ = ws::write_close(&mut socket);
    let _ = socket.shutdown(Shutdown::Both);
}
