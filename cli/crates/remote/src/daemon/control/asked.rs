use json::Value;

use super::Control;
use crate::daemon::pages::answered;
use crate::daemon::web;
use crate::value::{kind, number, object, string};

pub(super) fn told(control: &Control, hello: &Value) -> Option<Value> {
    Some(match kind(hello) {
        "ping" => object(vec![
            ("type", string("pong")),
            ("built", number(control.built)),
        ]),
        "status" => status(control),
        "update" => web::updated(control.web.as_ref(), hello, (control.runs)()),
        "web" => web::answered(control.web.as_ref(), hello),
        "page" => answered(control.pages.as_ref(), hello),
        _ => return None,
    })
}

fn status(control: &Control) -> Value {
    let pages = control.pages.running().into_iter().map(string).collect();
    let web = control.web.running().unwrap_or_default();
    let working = (control.runs)() + (control.working)();
    object(vec![
        ("type", string("status")),
        ("version", string(env!("CARGO_PKG_VERSION"))),
        ("pid", number(u64::from(std::process::id()))),
        ("started", number(control.started)),
        ("working", number(working as u64)),
        ("pages", Value::Array(pages)),
        ("web", string(web)),
    ])
}
