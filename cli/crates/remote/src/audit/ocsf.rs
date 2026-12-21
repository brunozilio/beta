use json::Value;

use super::kinds::{self, Class, Outcome};
use crate::value::{object, string};

pub const VERSION: &str = "1.10.0";
const RELEASE: &str = env!("CARGO_PKG_VERSION");
const ITSELF: [&str; 4] = ["server", "agent", "daemon", "webhook"];
const ADMINS: [&str; 2] = ["owner", "admin"];
const RESOURCES: [&str; 3] = ["task", "project", "squad"];
const PEOPLE: [&str; 2] = ["person", "as"];
const SERVICES: [&str; 2] = ["github", "jira"];
const ENTITIES: [&str; 6] = [
    "project",
    "connector",
    "provider",
    "setting",
    "watch",
    "workspace",
];

pub struct Fact<'a> {
    pub at_ms: i64,
    pub id: &'a str,
    pub name: &'a str,
    pub role: &'a str,
    pub via: &'a str,
    pub did: &'a str,
    pub fields: &'a [(&'a str, &'a str)],
}

impl Fact<'_> {
    fn field(&self, wanted: &str) -> &str {
        let found = self.fields.iter().find(|(name, _)| *name == wanted);
        found.map_or("", |(_, value)| value)
    }
}

fn number(value: impl Into<f64>) -> Value {
    Value::Number(value.into())
}

fn kind(id: &str, name: &str, role: &str) -> (u32, &'static str) {
    let itself = id == name && (ITSELF.contains(&id) || id.starts_with("watch "));
    match (id.is_empty(), itself, ADMINS.contains(&role)) {
        (true, _, _) => (0, "Unknown"),
        (_, true, _) => (3, "System"),
        (_, _, true) => (2, "Admin"),
        _ => (1, "User"),
    }
}

fn user(fact: &Fact) -> Value {
    let (type_id, kind) = kind(fact.id, fact.name, fact.role);
    let mut fields = vec![("type_id", number(type_id)), ("type", string(kind))];
    match fact.id.is_empty() {
        true => fields.push(("name", string("unknown"))),
        false => {
            fields.push(("uid", string(fact.id)));
            fields.push(("name", string(fact.name)));
        }
    }
    object(fields)
}

fn actor(fact: &Fact) -> Value {
    let mut fields = vec![("user", user(fact))];
    if !fact.role.is_empty() {
        fields.push(("iam_role", object(vec![("name", string(fact.role))])));
    }
    if !fact.field("session").is_empty() {
        let session = object(vec![("uid", string(fact.field("session")))]);
        fields.push(("session", session));
    }
    object(fields)
}

fn metadata() -> Value {
    let product = object(vec![
        ("name", string(sys::brand::name())),
        ("vendor_name", string(sys::brand::name())),
        ("version", string(RELEASE)),
    ]);
    object(vec![
        ("version", string(VERSION)),
        ("product", product),
        ("log_name", string("audit")),
    ])
}

fn outcome(outcome: Outcome) -> Vec<(&'static str, Value)> {
    let (severity, named, status, detail) = match outcome {
        Outcome::Done => (1, "Informational", 1, ""),
        Outcome::Failed => (2, "Low", 2, "failed"),
        Outcome::Refused => (3, "Medium", 2, "refused"),
    };
    let mut fields = vec![
        ("severity_id", number(severity)),
        ("severity", string(named)),
        ("status_id", number(status)),
        (
            "status",
            string(if status == 1 { "Success" } else { "Failure" }),
        ),
    ];
    if !detail.is_empty() {
        fields.push(("status_detail", string(detail)));
    }
    fields
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn entity(act: &str, fact: &Fact) -> (Value, &'static str) {
    if let Some((_, path, _)) = kinds::directory(act) {
        let group = vec![("type", string("group")), ("uid", string(last(path)))];
        return (object(group), "");
    }
    let found = ENTITIES.iter().find(|key| !fact.field(key).is_empty());
    let Some(key) = found else {
        let first = act.split(' ').next().unwrap_or(act);
        let named = match SERVICES.contains(&first) {
            true => vec![("type", string("connector")), ("name", string(first))],
            false => vec![("type", string(first)), ("name", string(act))],
        };
        return (object(named), "");
    };
    let named = match *key {
        "project" => "uid",
        _ => "name",
    };
    let value = string(fact.field(key));
    (object(vec![("type", string(*key)), (named, value)]), key)
}

fn target(act: &str, fact: &Fact) -> Value {
    if let Some((_, path, _)) = kinds::directory(act) {
        return object(vec![("uid", string(last(path)))]);
    }
    match fact.field("person") {
        "" => user(fact),
        person => object(vec![("name", string(person))]),
    }
}

fn resources(fact: &Fact) -> Value {
    let given = RESOURCES.iter().filter(|key| !fact.field(key).is_empty());
    let each = |key: &&str| {
        object(vec![
            ("type", string(*key)),
            ("uid", string(fact.field(key))),
        ])
    };
    Value::Array(given.map(each).collect())
}

fn own(class: Class, act: &str, fact: &Fact) -> (Vec<(&'static str, Value)>, Vec<&'static str>) {
    match class {
        Class::Authentication => (vec![("user", user(fact))], Vec::new()),
        Class::UserManagement => {
            let mut fields = vec![("user", target(act, fact))];
            if !fact.field("as").is_empty() {
                let role = object(vec![("name", string(fact.field("as")))]);
                fields.push(("iam_roles", Value::Array(vec![role])));
            }
            (fields, PEOPLE.to_vec())
        }
        Class::RoleManagement => {
            let role = object(vec![("name", string("people"))]);
            (vec![("iam_role", role)], Vec::new())
        }
        Class::EntityManagement => {
            let (entity, used) = entity(act, fact);
            (vec![("entity", entity)], vec![used])
        }
        Class::ApiActivity => {
            let service = object(vec![("name", string(sys::brand::name()))]);
            let api = object(vec![("operation", string(act)), ("service", service)]);
            let mut fields = vec![("api", api)];
            let resources = resources(fact);
            if resources.as_array().is_some_and(|all| !all.is_empty()) {
                fields.push(("resources", resources));
            }
            (fields, RESOURCES.to_vec())
        }
    }
}

pub fn event(fact: &Fact) -> (Class, Value) {
    let (act, outcome) = kinds::outcome(fact.did);
    let (class, activity) = kinds::classify(act, fact.fields);
    let (category, category_name) = class.category();
    let named = class.activity(activity);
    let mut body = vec![
        ("category_uid", number(category)),
        ("category_name", string(category_name)),
        ("class_uid", number(class.uid())),
        ("class_name", string(class.name())),
        ("activity_id", number(activity)),
        ("activity_name", string(named)),
        ("type_uid", number(class.uid() * 100 + activity)),
        ("type_name", string(format!("{}: {named}", class.name()))),
    ];
    body.extend(self::outcome(outcome));
    if let Some((_, _, status)) = kinds::directory(act) {
        body.push(("status_code", string(status.to_string())));
    }
    body.push(("time", Value::Number(fact.at_ms as f64)));
    body.push(("message", string(fact.did)));
    body.push(("metadata", metadata()));
    body.push(("actor", actor(fact)));
    let via = if fact.via.is_empty() {
        "unknown"
    } else {
        fact.via
    };
    body.push(("src_endpoint", object(vec![("name", string(via))])));
    let (fields, used) = own(class, act, fact);
    body.extend(fields);
    let left = fact
        .fields
        .iter()
        .filter(|(name, _)| *name != "session" && !used.contains(name));
    let left: Vec<(&str, Value)> = left.map(|(name, value)| (*name, string(*value))).collect();
    if !left.is_empty() {
        body.push(("unmapped", object(left)));
    }
    (class, object(body))
}

#[cfg(test)]
mod tests;
