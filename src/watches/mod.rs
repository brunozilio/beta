mod event;
mod hook;
mod schedule;
mod shelf;

pub use event::{message, run_id, said};
pub use hook::{
    Delivered, Hook, LARGEST_BODY, Signature, TOKEN_CHARS, event, heading, hooked_at, same, signed,
    token_fits,
};
pub use schedule::{Fresh, due, fresh, headline, items, title};
pub use shelf::{Address, Run, Shelf, Tally};

use json::Value;

const LONGEST_NAME: usize = 40;

pub const ALERT: &str = "An alert is firing in production; its details are below. Load the incident skill and follow it: hand the investigation to the sre agent, check its evidence yourself, and when it points to a defect write the bug and ask the person on call before anything reaches the tracker. When the alert is noise or its bug is already tracked, say so in one short paragraph and stop. Never fix, restart, scale or roll back anything.";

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
        if prompt.is_empty() {
            return Err(format!(
                "the watch {name} needs a prompt that says what each run does"
            ));
        }
        let given = value.get("trigger").unwrap_or(&Value::Null);
        let every = match field(given, "kind") {
            "webhook" => 0,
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
        })
    }

    pub fn value(&self) -> Value {
        let trigger = match &self.trigger {
            Trigger::Clock => object(vec![("kind", text("clock"))]),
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
        object(vec![
            ("name", text(&self.name)),
            ("folder", text(&self.folder)),
            ("prompt", text(&self.prompt)),
            ("every", Value::Number(self.every as f64)),
            ("paused", Value::Bool(self.paused)),
            ("trigger", trigger),
        ])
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
mod tests {
    use super::*;

    pub(crate) fn polling() -> Watch {
        Watch {
            name: "datadog-sre".to_string(),
            folder: "/work".to_string(),
            prompt: "Investigate the alert.".to_string(),
            every: 15,
            paused: false,
            trigger: Trigger::Poll(Poll {
                service: "datadog".to_string(),
                path: "/api/v1/monitor/search".to_string(),
                items: "monitors".to_string(),
                key: "id".to_string(),
                title: "name".to_string(),
            }),
        }
    }

    #[test]
    fn a_watch_survives_being_written_and_read_back() {
        let watch = polling();
        assert_eq!(Watch::read(&watch.value()), Ok(watch.clone()));
        let clock = Watch {
            trigger: Trigger::Clock,
            paused: true,
            ..watch
        };
        assert_eq!(Watch::read(&clock.value()), Ok(clock));
        let heard = Watch {
            trigger: Trigger::Event(Listen {
                service: "pager".to_string(),
                event: "incident.created".to_string(),
                arguments: r#"{"severity":"P1"}"#.to_string(),
                push: true,
            }),
            ..polling()
        };
        assert_eq!(Watch::read(&heard.value()), Ok(heard));
        let hooked = Watch {
            every: 0,
            trigger: Trigger::Webhook(Hook {
                token: "t".repeat(TOKEN_CHARS),
                signature: None,
            }),
            ..polling()
        };
        assert_eq!(Watch::read(&hooked.value()), Ok(hooked));
    }

    #[test]
    fn a_broken_watch_says_what_to_fix() {
        let read = |text: &str| Watch::read(&json::parse(text).unwrap()).unwrap_err();
        assert!(read(r#"{"name":"Bad Name"}"#).contains("lowercase letters"));
        assert!(read(r#"{"name":"a","folder":"work"}"#).contains("full path"));
        assert!(read(r#"{"name":"a","folder":"/w","prompt":" "}"#).contains("prompt"));
        let every = r#"{"name":"a","folder":"/w","prompt":"p","every":0.5}"#;
        assert!(read(every).contains("whole number of minutes"));
        let kind = r#"{"name":"a","folder":"/w","prompt":"p","every":5,"trigger":{"kind":"x"}}"#;
        assert!(read(kind).contains("use `clock`, `poll`, `event` or `webhook`"));
        let event = r#"{"name":"a","folder":"/w","prompt":"p","every":5,"trigger":{"kind":"event","service":"pager"}}"#;
        assert!(read(event).contains("`event`, the name"));
        let listed = r#"{"name":"a","folder":"/w","prompt":"p","every":5,"trigger":{"kind":"event","service":"p","event":"e","arguments":[1]}}"#;
        assert!(read(listed).contains("JSON object"));
        let path = r#"{"name":"a","folder":"/w","prompt":"p","every":5,
            "trigger":{"kind":"poll","service":"datadog","path":"https://x"}}"#;
        assert!(read(path).contains("starting with /"));
    }

    #[test]
    fn names_are_plain_and_short() {
        assert!(named("datadog-sre").is_ok());
        for bad in ["", "-x", "a/b", "A", "a b", &"a".repeat(41)] {
            assert!(named(bad).is_err(), "{bad}");
        }
    }
}
