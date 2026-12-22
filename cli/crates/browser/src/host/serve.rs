use std::sync::Arc;
use std::thread;
use std::time::Duration;

use encoding::base64;
use encoding::hmac::hmac_sha256;
use httpd::{Handler, Request, Responder};
use json::Value;

use super::RPC;
use super::guard::Guard;
use super::knock::{NONCE_HEADER, PROOF_HEADER};
use super::proof;
use super::wire::{browsers_json, resolved_json};
use crate::home::Home;
use crate::hub::{self, Hub};
use crate::value::{object, string, text, whole};
use crate::{logic, socket};

pub(super) const SOCKET: &str = "/api/browser/socket";
const LOGIC: &str = "/api/browser/logic.js";

pub fn handler(hub: Hub, key: Vec<u8>, home: Home) -> Handler {
    let guard = Guard::new(&key);
    Arc::new(move |request: &Request, responder: &mut Responder| {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", SOCKET) => upgrade((&hub, &home), &key, request, responder),
            ("GET", LOGIC) => serve_logic(&key, responder),
            ("POST", RPC) => serve_rpc(&hub, &guard, request, responder),
            _ => responder.text(404, "not found"),
        }
    })
}

pub(super) fn from_an_extension(request: &Request) -> bool {
    let origin = request.header("origin");
    origin.is_some_and(|origin| origin.starts_with("chrome-extension://"))
}

pub(super) fn upgrade(
    (hub, home): (&Hub, &Home),
    key: &[u8],
    request: &Request,
    responder: &mut Responder,
) -> Result<(), String> {
    if !from_an_extension(request) {
        return responder.text(403, "only the browser extension connects here");
    }
    if home.paused() {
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
    let (hub, key) = (hub.clone(), proof::socket_key(key));
    thread::spawn(move || socket::serve(hub, &key, socket));
    Ok(())
}

pub(super) fn serve_logic(key: &[u8], responder: &mut Responder) -> Result<(), String> {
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
    guard: &Guard,
    request: &Request,
    responder: &mut Responder,
) -> Result<(), String> {
    let asked = String::from_utf8_lossy(&request.body);
    let Ok(asked) = json::parse(&asked) else {
        return responder.text(400, "send a JSON body");
    };
    if text(&asked, "op") == "greet" {
        return greet(guard, &asked, responder);
    }
    let nonce = request.header(NONCE_HEADER).unwrap_or_default();
    let shown = request.header(PROOF_HEADER).unwrap_or_default();
    let Some(nonce) = guard.admit(nonce, shown, &request.body) else {
        return responder.text(
            403,
            "prove the browser key first: greet, then sign the request with the nonce given",
        );
    };
    let answer = local_op(hub, &asked).to_json();
    let signed = guard.sign(&nonce, answer.as_bytes());
    let headers = [
        ("Content-Type", "application/json"),
        (PROOF_HEADER, signed.as_str()),
    ];
    responder.send(200, &headers, answer.as_bytes())
}

fn greet(guard: &Guard, asked: &Value, responder: &mut Responder) -> Result<(), String> {
    let Some(theirs) = proof::nonce_of(text(asked, "nonce")) else {
        return responder.text(400, "send a nonce of 32 bytes in base64");
    };
    let greeting = guard.greet(&theirs)?;
    let answer = object(vec![
        ("proof", string(greeting.proof)),
        ("nonce", string(base64::encode(&greeting.nonce))),
    ]);
    let json = [("Content-Type", "application/json")];
    responder.send(200, &json, answer.to_json().as_bytes())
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
pub(crate) mod tests;
