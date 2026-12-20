mod event;
mod hook;
mod schedule;
mod shelf;

pub use event::{handed, message, run_id, said};
pub use hook::{
    Delivered, Hook, LARGEST_BODY, Signature, TOKEN_CHARS, event, heading, hooked_at, same, signed,
    token_fits,
};
pub use schedule::{Fresh, due, fresh, headline, items, title};
pub use shelf::{Address, Run, Shelf, Tally};

use json::Value;

const LONGEST_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trigger {
    Clock,
    Poll(Poll),
    Event(Listen),
    Webhook(Hook),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listen {
    pub service: String,
    pub event: String,
    pub arguments: String,
    pub push: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poll {
    pub service: String,
    pub path: String,
    pub items: String,
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    pub name: String,
    pub folder: String,
    pub prompt: String,
    pub every: u64,
    pub paused: bool,
    pub trigger: Trigger,
    pub workflow: String,
    pub cron: String,
    pub digest: String,
}

pub(crate) fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

pub fn named(name: &str) -> Result<(), String> {
    let fits = !name.is_empty() && name.len() <= LONGEST_NAME && !name.starts_with('-');
    let plain = name
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if fits && plain {
        return Ok(());
    }
    Err(format!(
        "`{name}` cannot name a watch; use up to {LONGEST_NAME} lowercase letters, digits and dashes"
    ))
}

fn minutes(value: &Value, name: &str) -> Result<u64, String> {
    let every = value.get("every").and_then(Value::as_f64).unwrap_or(0.0);
    if every < 1.0 || every.fract() != 0.0 || every > 10_080.0 {
        return Err(format!(
            "the watch {name} needs `every`, a whole number of minutes from 1 to 10080"
        ));
    }
    Ok(every as u64)
}

fn timed(given: &Value, name: &str) -> Result<String, String> {
    let cron = field(given, "cron").trim();
    if cron.is_empty() {
        return Ok(String::new());
    }
    if field(given, "kind") != "clock" {
        return Err(format!(
            "the watch {name} has a `cron` on a trigger that is not a clock; only a clock takes one"
        ));
    }
    crate::tools::cron::Schedule::parse(cron)
        .map(|_| cron.to_string())
        .map_err(|problem| format!("the watch {name} has a bad `cron`: {problem}"))
}

fn listen(value: &Value, name: &str) -> Result<Listen, String> {
    let arguments = match value.get("arguments") {
        None | Some(Value::Null) => "{}".to_string(),
        Some(given) if given.as_object().is_some() => given.to_json(),
        Some(_) => {
            return Err(format!(
                "the event of the watch {name} takes `arguments` as a JSON object"
            ));
        }
    };
    let listen = Listen {
        service: field(value, "service").to_string(),
        event: field(value, "event").to_string(),
        arguments,
        push: field(value, "delivery") == "push",
    };
    if listen.service.is_empty() || listen.event.is_empty() {
        return Err(format!(
            "the event of the watch {name} needs `service`, an MCP connector, and `event`, the name of one of its events"
        ));
    }
    Ok(listen)
}

fn trigger(value: &Value, name: &str) -> Result<Trigger, String> {
    match field(value, "kind") {
        "clock" => Ok(Trigger::Clock),
        "poll" => {
            let poll = Poll {
                service: field(value, "service").to_string(),
                path: field(value, "path").to_string(),
                items: field(value, "items").to_string(),
                key: field(value, "key").to_string(),
                title: field(value, "title").to_string(),
            };
            if poll.service.is_empty() || !poll.path.starts_with('/') {
                return Err(format!(
                    "the poll of the watch {name} needs `service`, a connector, and `path`, starting with /"
                ));
            }
            Ok(Trigger::Poll(poll))
        }
        "event" => listen(value, name).map(Trigger::Event),
        "webhook" => hook::read(value, name).map(Trigger::Webhook),
        other => Err(format!(
            "the watch {name} has the trigger `{other}`; use `clock`, `poll`, `event` or `webhook`"
        )),
    }
}

impl Watch {
    pub fn read(value: &Value) -> Result<Watch, String> {
        let name = field(value, "name").to_string();
        named(&name)?;
        let folder = field(value, "folder").to_string();
        if !folder.starts_with('/') {
            return Err(format!(
                "the watch {name} needs the full path of its folder"
            ));
        }
        let prompt = field(value, "prompt").trim().to_string();
        let workflow = field(value, "workflow").trim().to_string();
        if prompt.is_empty() && workflow.is_empty() {
            return Err(format!(
                "the watch {name} needs a prompt that says what each run does, or the workflow it starts"
            ));
        }
        let given = value.get("trigger").unwrap_or(&Value::Null);
        let cron = timed(given, &name)?;
        let every = match (field(given, "kind"), cron.is_empty()) {
            ("webhook", _) | (_, false) => 0,
            _ => minutes(value, &name)?,
        };
        let trigger = trigger(given, &name)?;
        Ok(Watch {
            name,
            folder,
            prompt,
            every,
            paused: value.get("paused") == Some(&Value::Bool(true)),
            trigger,
            workflow,
            cron,
            digest: field(value, "digest").to_string(),
        })
    }

    pub fn value(&self) -> Value {
        let trigger = match &self.trigger {
            Trigger::Clock if self.cron.is_empty() => object(vec![("kind", text("clock"))]),
            Trigger::Clock => object(vec![("kind", text("clock")), ("cron", text(&self.cron))]),
            Trigger::Poll(poll) => object(vec![
                ("kind", text("poll")),
                ("service", text(&poll.service)),
                ("path", text(&poll.path)),
                ("items", text(&poll.items)),
                ("key", text(&poll.key)),
                ("title", text(&poll.title)),
            ]),
            Trigger::Event(listen) => object(vec![
                ("kind", text("event")),
                ("service", text(&listen.service)),
                ("event", text(&listen.event)),
                (
                    "arguments",
                    json::parse(&listen.arguments).unwrap_or(Value::Null),
                ),
                ("delivery", text(if listen.push { "push" } else { "poll" })),
            ]),
            Trigger::Webhook(hook) => hook::value(hook),
        };
        let mut fields = vec![
            ("name", text(&self.name)),
            ("folder", text(&self.folder)),
            ("prompt", text(&self.prompt)),
            ("every", Value::Number(self.every as f64)),
            ("paused", Value::Bool(self.paused)),
            ("trigger", trigger),
            ("workflow", text(&self.workflow)),
        ];
        if !self.digest.is_empty() {
            fields.push(("digest", text(&self.digest)));
        }
        object(fields)
    }

    pub fn toggle(&mut self) {
        self.paused = !self.paused;
        if !self.paused {
            self.digest.clear();
        }
    }

    pub fn source(&self) -> &str {
        match &self.trigger {
            Trigger::Clock => "",
            Trigger::Poll(poll) => &poll.service,
            Trigger::Event(listen) => &listen.service,
            Trigger::Webhook(_) => "webhook",
        }
    }
}

#[cfg(test)]
mod tests;
