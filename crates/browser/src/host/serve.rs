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
mod tests;
