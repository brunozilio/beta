use json::Value;

use super::Agents;
use crate::daemon::gate::Gate;
use crate::daemon::pages::answered;
use crate::daemon::web;
use crate::value::{kind, number, object, string, text};

pub(super) fn told(agents: &Agents, hello: &Value) -> Option<Value> {
    Some(match kind(hello) {
        "ping" => object(vec![
            ("type", string("pong")),
            ("built", number(agents.built)),
        ]),
        "status" => status(agents),
        "dismiss" => {
            agents.router.dismiss(text(hello, "person"));
            object(vec![("type", string("dismissed"))])
        }
        "update" => web::updated(agents.web.as_ref(), hello, agents.router.working()),
        "web" => web::answered(agents.web.as_ref(), hello),
        "page" => answered(agents.pages.as_ref(), hello),
        "phones" => phones(&agents.gate, hello),
        _ => return None,
    })
}

fn status(agents: &Agents) -> Value {
    let pages = agents.pages.running().into_iter().map(string).collect();
    let web = agents.web.running().unwrap_or_default();
    let working = agents.router.working() + (agents.working)();
    object(vec![
        ("type", string("status")),
        ("version", string(env!("CARGO_PKG_VERSION"))),
        ("pid", number(u64::from(std::process::id()))),
        ("started", number(agents.started)),
        ("sessions", number(agents.router.sessions() as u64)),
        ("working", number(working as u64)),
        ("phone", number(u64::from(agents.gate.opened()))),
        ("pages", Value::Array(pages)),
        ("web", string(web)),
    ])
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
