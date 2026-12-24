use super::{Act, LONGEST, act};
use crate::lanes::LANES;
use crate::routes::Call;
use crate::value::{cut, holds, text, whole};
use json::Value;

pub(super) const TAKES: [&str; 6] = [
    "PUT /api/server",
    "PUT /api/server/queue",
    "PUT /api/server/restart",
    "PUT /api/server/version",
    "PUT /api/server/workers",
    "DELETE /api/server/workers",
];

fn named(body: &Value) -> String {
    let lane = LANES.into_iter().find(|lane| *lane == text(body, "lane"));
    lane.unwrap_or("").to_string()
}

fn limited(body: &Value) -> Vec<(&'static str, String)> {
    let limit = whole(body, "limit").unwrap_or(0).to_string();
    vec![("lane", named(body)), ("limit", limit)]
}

pub(super) fn done(call: &Call) -> Act {
    let on = holds(call.body.get("resume"));
    match call.route {
        "DELETE /api/server/workers" => {
            let worker = cut(text(&call.body, "worker"), LONGEST);
            act("worker disconnect", vec![("worker", worker)])
        }
        "PUT /api/server/restart" => {
            let on = if on { "on" } else { "off" };
            act("resume change", vec![("resume", on.to_string())])
        }
        "PUT /api/server/queue" => {
            let lane = vec![("lane", named(&call.body))];
            match call.body.get("paused") {
                Some(Value::Bool(true)) => act("lanes pause", lane),
                _ => act("lanes resume", lane),
            }
        }
        "PUT /api/server/version" => {
            let on = if holds(call.body.get("on")) {
                "on"
            } else {
                "off"
            };
            act("update change", vec![("update", on.to_string())])
        }
        "PUT /api/server/workers" => {
            let limit = whole(&call.body, "limit").unwrap_or(0).to_string();
            let worker = cut(text(&call.body, "worker"), LONGEST);
            act("limit change", vec![("worker", worker), ("limit", limit)])
        }
        _ => act("limit change", limited(&call.body)),
    }
}
