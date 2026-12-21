use crate::acts::Act;
use crate::routes::Call;
use crate::threads::edits::KINDS;
use crate::value::{cut, text};
use json::Value;

const LONGEST: usize = 80;

pub fn of(call: &Call) -> Option<Act> {
    let body = &call.body;
    let thread = || ("thread", cut(text(body, "thread"), LONGEST));
    let comment = || ("comment", cut(text(body, "comment"), LONGEST));
    let (did, fields) = match call.route {
        "POST /api/cards/:id/threads" => ("thread open", Vec::new()),
        "POST /api/cards/:id/comments" => ("thread reply", vec![thread()]),
        "PATCH /api/cards/:id/comments" => ("comment edit", vec![thread(), comment()]),
        "DELETE /api/cards/:id/comments" => ("comment remove", vec![thread(), comment()]),
        "POST /api/cards/:id/reactions" => {
            let kind = KINDS.into_iter().find(|each| *each == text(body, "kind"));
            let kind = ("reaction", kind.unwrap_or("").to_string());
            ("comment react", vec![thread(), comment(), kind])
        }
        "POST /api/cards/:id/resolve" => match body.get("resolved") {
            Some(Value::Bool(false)) => ("thread reopen", vec![thread()]),
            _ => ("thread resolve", vec![thread()]),
        },
        "POST /api/cards/:id/notes" => match body.get("requested") {
            Some(Value::Bool(true)) => ("review request changes", Vec::new()),
            _ => ("review notes send", Vec::new()),
        },
        _ => return None,
    };
    Some(Act { did, fields })
}
