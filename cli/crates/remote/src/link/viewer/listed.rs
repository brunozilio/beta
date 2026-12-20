use json::Value;

use crate::value::{text, whole};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub workspace: String,
    pub state: String,
    pub origin: String,
    pub said: String,
    pub outcome: String,
    pub touched: u64,
    pub ended: bool,
    pub held: bool,
}

fn entry(session: &Value, ended: bool) -> Listed {
    let touched = if ended { "at" } else { "touched" };
    Listed {
        id: text(session, "id").to_string(),
        title: text(session, "title").to_string(),
        workspace: text(session, "workspace").to_string(),
        state: if ended {
            "ended"
        } else {
            text(session, "state")
        }
        .to_string(),
        origin: text(session, "origin").to_string(),
        said: text(session, "said").to_string(),
        outcome: text(session, "outcome").to_string(),
        touched: whole(session, touched).unwrap_or(0),
        ended,
        held: session.get("held") == Some(&Value::Bool(true)),
    }
}

pub(super) fn listed(value: &Value) -> Vec<Listed> {
    let part = |key: &str, ended: bool| {
        let list = value.get(key).and_then(Value::as_array).unwrap_or_default();
        list.iter()
            .map(|session| entry(session, ended))
            .collect::<Vec<_>>()
    };
    let mut all = part("sessions", false);
    all.extend(part("ended", true));
    all
}
