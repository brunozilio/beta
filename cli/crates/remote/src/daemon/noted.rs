use std::path::Path;

use access::Principal;
use json::Value;

use crate::audit::{self, By};
use crate::value::{kind, text};

const LONGEST: usize = 64;
const LOOKS: [&str; 2] = ["ping", "status"];

fn cut(value: &str) -> String {
    let plain = value.chars().filter(|each| !each.is_control());
    plain.take(LONGEST).collect()
}

pub(super) fn asked(home: &Path, hello: &Value) {
    let kind = kind(hello);
    if LOOKS.contains(&kind) {
        return;
    }
    let on = match hello.get("on") {
        Some(Value::Bool(true)) => " on",
        Some(Value::Bool(false)) => " off",
        _ => "",
    };
    let (plugin, person) = (cut(text(hello, "plugin")), cut(text(hello, "person")));
    let fields = [
        ("plugin", plugin.as_str()),
        ("person", person.as_str()),
        ("workspace", text(hello, "workspace")),
    ];
    By::owner("terminal").note(home, &format!("daemon {}{on}", cut(kind)), &fields);
}

pub(super) fn refused(home: &Path, hello: &Value) {
    let way = match kind(hello) {
        "phone" => "phone",
        _ => "terminal",
    };
    let fields = [("via", way), ("asked", &cut(kind(hello)))];
    audit::note(home, ("", ""), "enter refused", &fields);
}

pub(super) fn delivered(home: &Path, hello: &Value, told: &Value) {
    let did = match kind(told) {
        "accepted" => "webhook",
        _ => "webhook refused",
    };
    let watch = cut(text(hello, "watch"));
    By::itself("webhook", "daemon").note(home, did, &[("watch", &watch)]);
}

pub(super) fn came(home: &Path, person: &Principal, did: &str) {
    let by = By {
        who: person.clone(),
        via: "phone",
    };
    by.note(home, did, &[]);
}

#[cfg(test)]
mod tests;
