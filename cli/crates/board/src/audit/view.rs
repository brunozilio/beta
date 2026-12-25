use crate::value::{object, string, text};
use json::Value;
use telemetry::logs::{pairs, plain, records};
use toolbox::calendar::instant_seconds;

const NANOS: f64 = 1e6;
const DEEPEST: usize = 8;
const ITSELF: [&str; 2] = ["server", "daemon"];
const STARTED: [&str; 2] = ["server", "daemon run"];
const NAMING: [&str; 3] = ["task title", "task priority", "task type"];
const AGENT: [&str; 4] = [
    "tool",
    "agent start",
    "conversation compact",
    "conversation rewrite",
];
const ENDINGS: [&str; 2] = ["refused", "failed"];

pub struct Entry {
    pub at: i64,
    pub who: String,
    pub name: String,
    pub role: String,
    pub via: String,
    pub did: String,
    pub outcome: &'static str,
    pub class: String,
    pub activity: String,
    pub fields: Vec<(String, String)>,
    pub links: Vec<(&'static str, String)>,
    pub raw: Value,
}

fn ended(did: &str) -> (String, &'static str) {
    let cut =
        |outcome: &'static str| Some((did.strip_suffix(outcome)?.strip_suffix(' ')?, outcome));
    let (act, outcome) = ENDINGS.into_iter().find_map(cut).unwrap_or((did, "done"));
    (act.to_string(), outcome)
}

fn shown(value: &Value) -> Option<String> {
    match value {
        Value::String(said) => Some(said.clone()),
        Value::Number(number) if number.fract() == 0.0 => Some(format!("{}", *number as i64)),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn flat(prefix: &str, value: &Value, depth: usize, out: &mut Vec<(String, String)>) {
    let key = |name: &str| match prefix {
        "" => name.to_string(),
        _ => format!("{prefix}.{name}"),
    };
    match value {
        Value::Object(fields) if depth < DEEPEST => {
            for (name, inner) in fields {
                flat(&key(name), inner, depth + 1, out);
            }
        }
        Value::Array(items) if items.iter().all(|item| shown(item).is_some()) => {
            let joined: Vec<String> = items.iter().filter_map(shown).collect();
            out.push((prefix.to_string(), joined.join(", ")));
        }
        Value::Array(items) if depth < DEEPEST => {
            for (at, inner) in items.iter().enumerate() {
                flat(&key(&at.to_string()), inner, depth + 1, out);
            }
        }
        other => out.extend(shown(other).map(|said| (prefix.to_string(), said))),
    }
}

fn found<'a>(fields: &'a [(String, String)], key: &str) -> &'a str {
    let hit = fields.iter().find(|(name, _)| name == key);
    hit.map_or("", |(_, value)| value.as_str())
}

fn linked(given: [String; 3], who: &str) -> Vec<(&'static str, String)> {
    let kinds = ["task", "project", "session"].into_iter().zip(given);
    let mut links: Vec<(&'static str, String)> =
        kinds.filter(|(_, value)| !value.is_empty()).collect();
    if !who.is_empty() {
        links.push(("person", who.to_string()));
    }
    links
}

fn either(first: String, second: &str) -> String {
    match first.is_empty() {
        true => second.to_string(),
        false => first,
    }
}

fn former(raw: Value) -> Option<Entry> {
    let fields: Vec<(String, String)> = raw
        .as_object()?
        .iter()
        .filter_map(|(name, value)| Some((name.clone(), shown(value)?)))
        .collect();
    let at = instant_seconds(text(&raw, "at")).map_or(0, |seconds| seconds * 1000);
    let (did, outcome) = ended(text(&raw, "did"));
    let who = text(&raw, "id").to_string();
    let given = ["task", "project", "session"].map(|key| found(&fields, key).to_string());
    let links = linked(given, &who);
    Some(Entry {
        at,
        name: text(&raw, "name").to_string(),
        role: text(&raw, "role").to_string(),
        via: text(&raw, "via").to_string(),
        who,
        did,
        outcome,
        class: String::new(),
        activity: String::new(),
        fields,
        links,
        raw,
    })
}

fn resource(body: &Value, kind: &str) -> String {
    let all = body
        .get("resources")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let hit = all.iter().find(|each| text(each, "type") == kind);
    hit.map_or(String::new(), |each| text(each, "uid").to_string())
}

fn modern(record: &Value, raw: Value) -> Entry {
    let attributes = pairs(
        record
            .get("attributes")
            .and_then(Value::as_array)
            .unwrap_or_default(),
    );
    let body = record.get("body").map(plain).unwrap_or(Value::Null);
    let mut fields = Vec::new();
    flat("", &attributes, 0, &mut fields);
    flat("", &body, 0, &mut fields);
    for key in ["severityText", "eventName", "traceId", "spanId"] {
        fields.extend(
            record
                .get(key)
                .and_then(shown)
                .map(|said| (key.to_string(), said)),
        );
    }
    let nanos = record
        .get("timeUnixNano")
        .and_then(shown)
        .and_then(|at| at.parse::<f64>().ok());
    let (did, _) = ended(found(&fields, "message"));
    let outcome = match found(&fields, "status_detail") {
        "refused" => "refused",
        "failed" => "failed",
        _ => "done",
    };
    let roles = attributes
        .get("user.roles")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let who = found(&fields, "user.id").to_string();
    let task = either(resource(&body, "task"), found(&fields, "unmapped.task"));
    let entity = match found(&fields, "entity.type") {
        "project" => found(&fields, "entity.uid"),
        _ => found(&fields, "unmapped.project"),
    };
    let project = either(resource(&body, "project"), entity);
    let session = found(&fields, "actor.session.uid").to_string();
    let links = linked([task, project, session], &who);
    Entry {
        at: nanos.map_or(0, |nanos| (nanos / NANOS) as i64),
        name: found(&fields, "user.name").to_string(),
        role: roles.first().and_then(shown).unwrap_or_default(),
        via: found(&fields, "src_endpoint.name").to_string(),
        who,
        did,
        outcome,
        class: found(&fields, "class_name").to_string(),
        activity: found(&fields, "activity_name").to_string(),
        fields,
        links,
        raw,
    }
}

pub fn entry(raw: Value) -> Option<Entry> {
    match records(&raw).first() {
        Some(record) => {
            let record = (*record).clone();
            Some(modern(&record, raw))
        }
        None => former(raw),
    }
}

impl Entry {
    pub fn field(&self, name: &str) -> &str {
        match found(&self.fields, &format!("unmapped.{name}")) {
            "" => found(&self.fields, name),
            value => value,
        }
    }

    pub fn own(&self) -> bool {
        let about = self.links.iter().any(|(kind, _)| *kind == "task");
        let started = self.did == "run" && STARTED.contains(&self.field("command"));
        let asked = self.did == "server start" || self.did.split(' ').next() == Some("daemon");
        let itself = ITSELF.contains(&self.who.as_str());
        started || asked || (itself && (!about || NAMING.contains(&self.did.as_str())))
    }

    pub fn agent(&self) -> bool {
        self.who == "agent" || AGENT.contains(&self.did.as_str())
    }

    pub fn searched(&self, wanted: &str) -> bool {
        let own = [
            &self.name,
            &self.who,
            &self.did,
            &self.via,
            &self.class,
            &self.activity,
        ];
        let values = self.fields.iter().map(|(_, value)| value);
        let mut all = own.into_iter().chain(values);
        wanted.is_empty() || all.any(|said| said.to_lowercase().contains(wanted))
    }

    pub fn value(self) -> Value {
        let (own, agent) = (self.own(), self.agent());
        let pair = |(key, value): (String, String)| Value::Array(vec![string(key), string(value)]);
        let links = self
            .links
            .into_iter()
            .map(|(kind, value)| (kind, string(value)));
        object(vec![
            ("at", Value::Number(self.at as f64)),
            ("who", string(self.who)),
            ("name", string(self.name)),
            ("role", string(self.role)),
            ("via", string(self.via)),
            ("did", string(self.did)),
            ("outcome", string(self.outcome)),
            ("own", Value::Bool(own)),
            ("agent", Value::Bool(agent)),
            ("class", string(self.class)),
            ("activity", string(self.activity)),
            (
                "fields",
                Value::Array(self.fields.into_iter().map(pair).collect()),
            ),
            ("links", object(links.collect())),
            ("record", self.raw),
        ])
    }
}

#[cfg(test)]
mod tests;
