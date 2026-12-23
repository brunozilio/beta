use crate::acts::Act;
use crate::routes::Call;
use crate::value::{cut, text};

pub const READ: &str = "second opinion";
pub const MENDED: &str = "finding send all";
pub const UNREAD: &str = "second opinion failed";
const NAMED: usize = 80;

pub fn of(call: &Call) -> Option<Act> {
    let named = |name: &'static str| (name, cut(text(&call.body, name), NAMED));
    let (did, fields) = match (call.route, text(&call.body, "act")) {
        ("POST /api/cards/:id/opinion", _) => ("second opinion request", vec![named("model")]),
        ("DELETE /api/cards/:id/opinion", _) => ("second opinion cancel", Vec::new()),
        (_, "fix") => ("finding send", vec![named("finding")]),
        (_, "fixall") => ("finding send all", Vec::new()),
        (_, "reply") => ("finding reply", vec![named("finding")]),
        (_, "restore") => ("finding reopen", vec![named("finding")]),
        (_, "ignore") => ("finding dismiss", vec![named("finding")]),
        _ => ("finding change", vec![named("finding")]),
    };
    Some(Act { did, fields })
}
