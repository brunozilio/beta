use super::page::send;
use super::visit::{Visit, loopback, read_body};
use sdk::ports::Handoff;
use std::net::TcpStream;

const PLAIN: &str = "text/plain; charset=utf-8";
const PREFLIGHT: &str = "access-control-allow-methods: GET, POST, OPTIONS\r\naccess-control-allow-headers: content-type\r\naccess-control-allow-private-network: true\r\n";

pub(super) fn served(stream: &mut TcpStream, visit: &Visit, handoff: &Handoff) -> Option<String> {
    if !loopback(&visit.host) {
        send(
            stream,
            "400 Bad Request",
            "",
            PLAIN,
            "Use the local address.",
        );
        return None;
    }
    let allowed = !visit.origin.is_empty() && visit.origin == handoff.origin;
    let cors = match allowed {
        true => format!(
            "access-control-allow-origin: {}\r\nvary: origin\r\n",
            handoff.origin
        ),
        false => String::new(),
    };
    let path = visit.path.as_str();
    match visit.method.as_str() {
        "OPTIONS" if allowed => {
            send(stream, "200 OK", &format!("{cors}{PREFLIGHT}"), PLAIN, "");
        }
        "GET" if path == handoff.status => {
            send(stream, "200 OK", &cors, "application/json", &handoff.told);
        }
        "POST" if path == handoff.path && allowed => match read_body(stream, visit.length) {
            Some(body) => {
                send(stream, "200 OK", &cors, PLAIN, "OK");
                return Some(body);
            }
            None => send(
                stream,
                "400 Bad Request",
                &cors,
                PLAIN,
                "The token did not arrive.",
            ),
        },
        "OPTIONS" | "POST" => send(
            stream,
            "403 Forbidden",
            "",
            PLAIN,
            "Only the service being connected may hand over a token.",
        ),
        _ => send(stream, "404 Not Found", "", PLAIN, "Not found."),
    }
    None
}
