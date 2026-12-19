use access::Permission;
use json::Value;

use super::Router;
use super::state::{State, error, send};
use crate::journal;
use crate::link::CLOSE;
use crate::value::kind;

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
    if !allowed {
        send(&entry.outbox, &error(REFUSED));
        let (name, role) = (&entry.principal.name, entry.principal.role.name());
        let asked: String = kind(body)
            .chars()
            .filter(|c| c.is_ascii_lowercase())
            .take(20)
            .collect();
        if asked != "keys" {
            journal::note(&state.home, &format!("refused {asked} to {name} ({role})"));
        }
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
