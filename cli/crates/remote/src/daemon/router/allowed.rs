use access::Permission;
use json::Value;

use super::Router;
use super::state::{State, error, send};
use crate::audit;
use crate::link::CLOSE;
use crate::value::{kind, text};

const LONGEST: usize = 20;
const QUIET: [&str; 3] = ["keys", "size", "close"];
const REFUSED: &str = "Your access does not allow that; ask who runs this computer for it.";

fn plain(body: &Value) -> bool {
    let reply = body.get("reply").and_then(Value::as_object);
    reply.is_some_and(|fields| fields.iter().all(|(name, _)| name == "allow"))
}

fn needed(body: &Value) -> Permission {
    match kind(body) {
        "open" | "close" | "size" => Permission::See,
        "start" => Permission::Start,
        "end" | "forget" => Permission::End,
        "reply" if plain(body) => Permission::Approve,
        _ => Permission::Drive,
    }
}

pub(super) fn allowed(state: &State, phone: u64, body: &Value) -> bool {
    let Some(entry) = state.phones.get(&phone) else {
        return false;
    };
    let allowed = entry.principal.may(needed(body));
    let asked: String = kind(body)
        .chars()
        .filter(char::is_ascii_lowercase)
        .take(LONGEST)
        .collect();
    if !allowed {
        send(&entry.outbox, &error(REFUSED));
    }
    if !QUIET.contains(&asked.as_str()) {
        let what = match allowed {
            true => asked,
            false => format!("{asked} refused"),
        };
        let named = text(body, "session");
        let session = entry.open.as_deref().filter(|_| named.is_empty());
        let fields = [
            ("role", entry.principal.role.name()),
            ("session", session.unwrap_or(named)),
            ("workspace", text(body, "workspace")),
            ("mode", text(body, "mode")),
        ];
        let who = (entry.principal.id.as_str(), entry.principal.name.as_str());
        audit::note(&state.home, who, &what, &fields);
    }
    allowed
}

impl Router {
    pub(in crate::daemon) fn dismiss(&self, id: &str) {
        let mut state = self.state();
        let theirs = |each: &super::Phone| !each.local && each.principal.id == id;
        let found = state.phones.iter().filter(|(_, each)| theirs(each));
        let phones: Vec<u64> = found.map(|(phone, _)| *phone).collect();
        for phone in phones {
            state.leave(phone);
            state.tickets.retain(|_, waiting| *waiting != phone);
            if let Some(entry) = state.phones.remove(&phone) {
                let _ = entry.outbox.send(CLOSE.to_string());
            }
        }
    }
}
