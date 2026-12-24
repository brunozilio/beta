use std::path::Path;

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
    let plugin = cut(text(hello, "plugin"));
    let fields = [
        ("plugin", plugin.as_str()),
        ("workspace", text(hello, "workspace")),
    ];
    By::owner("terminal").note(home, &format!("daemon {}{on}", cut(kind)), &fields);
}

pub(super) fn refused(home: &Path, hello: &Value) {
    let fields = [("via", "terminal"), ("asked", &cut(kind(hello)))];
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

#[cfg(test)]
mod tests;
