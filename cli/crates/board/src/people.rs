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

const ADMIN: [&str; 40] = [
    crate::everyone::TAKES,
    "GET /api/server/version",
    "PUT /api/server/version",
    "POST /api/server/update",
    "POST /api/server/update/now",
    "DELETE /api/server/update",
    "PUT /api/server/restart",
    "PUT /api/server/queue",
    "GET /api/server/usage",
    "GET /api/server/findings",
    "GET /api/server/engineer",
    "PUT /api/server/engineer",
    "POST /api/server/engineer",
    "GET /api/server/workers",
    "PUT /api/server/workers",
    "DELETE /api/server/workers",
    "GET /api/server",
    "PUT /api/server",
    "GET /api/permissions",
    "PUT /api/permissions",
    "PUT /api/tools",
    "GET /api/audit",
    "GET /api/spaces",
    "PUT /api/jira/query",
    "GET /api/folders",
    "POST /api/console",
    "POST /api/console/dialog",
    "POST /api/console/stop",
    "DELETE /api/console",
    "GET /api/people",
    "PUT /api/people",
    "POST /api/people",
    "DELETE /api/people",
    "POST /api/projects",
    "PUT /api/projects/:id",
    "DELETE /api/projects/:id",
    "GET /api/company",
    "PUT /api/company",
    "POST /api/company/token",
    "POST /api/company/test",
];
const ANYONE: [&str; 7] = [
    "PUT /api/profile",
    "PUT /api/profile/photo",
    "DELETE /api/profile/photo",
    "POST /api/inbox/read",
    "POST /api/inbox/snooze",
    "PUT /api/squad",
    "PUT /api/profile/email",
];
const APPROVER: [&str; 10] = [
    "POST /api/cards/:id/reviewed",
    "POST /api/cards/:id/plan",
    "POST /api/cards/:id/answer",
    "POST /api/cards/:id/drawing",
    "POST /api/cards/:id/threads",
    "POST /api/cards/:id/comments",
    "PATCH /api/cards/:id/comments",
    "DELETE /api/cards/:id/comments",
    "POST /api/cards/:id/reactions",
    "POST /api/cards/:id/resolve",
];

const OPERATOR: [&str; 8] = [
    "GET /api/accounts",
    "GET /api/mine",
    "GET /api/tools",
    "GET /api/github",
    "GET /api/github/repos",
    "GET /api/squad/files",
    "GET /api/rules",
    "DELETE /api/rules",
];

fn needed(route: &str) -> Role {
    if ANYONE.contains(&route) {
        return Role::Viewer;
    }
    if OPERATOR.contains(&route) {
        return Role::Operator;
    }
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

pub fn owner_of(card: &Card) -> Option<&str> {
    let owner = card.0.get("owner").filter(|owner| holds(Some(owner)))?;
    Some(text(owner, "id"))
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
        !self.alone || owner_of(card).is_none_or(|owner| owner == self.id)
    }

    pub fn acts_on(&self, card: &Card, gone: Option<&str>) -> bool {
        let Some(owner) = owner_of(card) else {
            return true;
        };
        owner == self.id || (self.is_at_least(Role::Admin) && gone == Some(owner))
    }

    pub fn claims(&self, card: &mut Card, gone: Option<&str>) -> bool {
        let may = self.acts_on(card, gone);
        if may && self.is_at_least(Role::Operator) {
            self.owns(card);
        }
        may
    }

    pub fn owns(&self, card: &mut Card) {
        let named = vec![
            ("id", string(&self.id)),
            ("name", string(&self.name)),
            ("role", string(self.role.name())),
        ];
        card.set("owner", object(named));
    }

    pub fn told(&self, event: &Value) -> Option<Value> {
        if let Some(only) = event.get("only") {
            return (only.as_str() == Some(&self.id)).then(|| event.clone());
        }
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
