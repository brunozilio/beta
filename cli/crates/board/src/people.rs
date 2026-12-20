use crate::card::Card;
use crate::value::{holds, object, string, text};
use access::Role;
use json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub alone: bool,
}

const ADMIN: [&str; 13] = [
    "GET /api/accounts",
    "GET /api/audit",
    "GET /api/spaces",
    "PUT /api/jira/query",
    "POST /api/folders/look",
    "GET /api/folders",
    "POST /api/projects",
    "PUT /api/projects/:id",
    "DELETE /api/projects/:id",
    "POST /api/console",
    "POST /api/console/dialog",
    "POST /api/console/stop",
    "DELETE /api/console",
];
const APPROVER: [&str; 2] = ["POST /api/cards/:id/plan", "POST /api/cards/:id/answer"];

fn needed(route: &str) -> Role {
    if ADMIN.contains(&route) {
        return Role::Admin;
    }
    if APPROVER.contains(&route) {
        return Role::Approver;
    }
    match route.starts_with("GET ") {
        true => Role::Viewer,
        false => Role::Operator,
    }
}

impl Person {
    pub fn server() -> Person {
        Person {
            id: "server".to_string(),
            name: "server".to_string(),
            role: Role::Owner,
            alone: false,
        }
    }

    pub fn by(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("id", string(&self.id)),
            ("name", string(&self.name)),
            ("role", string(self.role.name())),
            ("via", string("web")),
        ]
    }

    pub fn is_at_least(&self, role: Role) -> bool {
        self.role >= role
    }

    pub fn may(&self, route: &str) -> bool {
        self.is_at_least(needed(route))
    }

    pub fn sees(&self, card: &Card) -> bool {
        let owner = card.0.get("owner").filter(|owner| holds(Some(owner)));
        !self.alone || owner.is_none_or(|owner| text(owner, "id") == self.id)
    }

    pub fn takes(&self, card: &mut Card) {
        if holds(card.0.get("owner")) {
            return;
        }
        let named = vec![("id", string(&self.id)), ("name", string(&self.name))];
        card.set("owner", object(named));
    }

    pub fn told(&self, event: &Value) -> Option<Value> {
        if holds(event.get("console")) {
            return self.is_at_least(Role::Admin).then(|| event.clone());
        }
        if holds(event.get("gone")) || event.get("items").is_none() {
            return Some(event.clone());
        }
        let card = Card(event.clone());
        match self.sees(&card) {
            true => Some(card.0),
            false => Some(object(vec![
                ("id", string(card.id())),
                ("gone", Value::Bool(true)),
            ])),
        }
    }
}

#[cfg(test)]
mod tests;
