use crate::people::Person;
use crate::value::{figure, list, object, string, text, whole};
use json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub by: Who,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub by: Who,
    pub from: String,
    pub text: String,
    pub at: u64,
    pub edited: Option<u64>,
    pub reactions: Vec<(String, Vec<Who>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: String,
    pub path: String,
    pub side: String,
    pub line: u64,
    pub code: String,
    pub outdated: bool,
    pub comments: Vec<Comment>,
    pub resolved: Option<Stamp>,
    pub reopened: Option<Stamp>,
    pub rev: u64,
    pub sent: u64,
    pub sent_at: Option<u64>,
}

fn number(value: &Value, name: &str) -> Option<u64> {
    whole(value, name).and_then(|number| u64::try_from(number).ok())
}

impl Who {
    pub fn of(person: &Person) -> Who {
        Who {
            id: person.id.clone(),
            name: person.name.clone(),
        }
    }

    fn read(value: &Value) -> Who {
        Who {
            id: text(value, "id").to_string(),
            name: text(value, "name").to_string(),
        }
    }

    fn value(&self) -> Value {
        object(vec![("id", string(&self.id)), ("name", string(&self.name))])
    }
}

impl Stamp {
    pub fn now(person: &Person, at: u64) -> Stamp {
        Stamp {
            by: Who::of(person),
            at,
        }
    }

    fn read(value: Option<&Value>) -> Option<Stamp> {
        let value = value.filter(|value| value.as_object().is_some())?;
        Some(Stamp {
            by: Who::read(value.get("by")?),
            at: number(value, "at").unwrap_or(0),
        })
    }

    fn value(stamp: Option<&Stamp>) -> Value {
        let Some(stamp) = stamp else {
            return Value::Null;
        };
        object(vec![("by", stamp.by.value()), ("at", figure(stamp.at))])
    }
}

impl Comment {
    fn read(value: &Value) -> Comment {
        let reactions = value.get("reactions").and_then(Value::as_object);
        let each = |(kind, people): &(String, Value)| {
            let people = people.as_array().unwrap_or_default();
            (kind.clone(), people.iter().map(Who::read).collect())
        };
        Comment {
            id: text(value, "id").to_string(),
            by: Who::read(value.get("by").unwrap_or(&Value::Null)),
            from: text(value, "from").to_string(),
            text: text(value, "text").to_string(),
            at: number(value, "at").unwrap_or(0),
            edited: number(value, "edited"),
            reactions: reactions.unwrap_or_default().iter().map(each).collect(),
        }
    }

    fn value(&self) -> Value {
        let each = |(kind, people): &(String, Vec<Who>)| {
            (
                kind.clone(),
                Value::Array(people.iter().map(Who::value).collect()),
            )
        };
        let kept = self
            .reactions
            .iter()
            .filter(|(_, people)| !people.is_empty());
        let edited = self.edited.map_or(Value::Null, figure);
        let mut fields = vec![
            ("id", string(&self.id)),
            ("by", self.by.value()),
            ("text", string(&self.text)),
            ("at", figure(self.at)),
            ("edited", edited),
            ("reactions", Value::Object(kept.map(each).collect())),
        ];
        if !self.from.is_empty() {
            fields.push(("from", string(&self.from)));
        }
        object(fields)
    }
}

impl Thread {
    pub fn read(value: &Value) -> Thread {
        Thread {
            id: text(value, "id").to_string(),
            path: text(value, "path").to_string(),
            side: text(value, "side").to_string(),
            line: number(value, "line").unwrap_or(0),
            code: text(value, "code").to_string(),
            outdated: value.get("outdated") == Some(&Value::Bool(true)),
            comments: list(value, "comments").iter().map(Comment::read).collect(),
            resolved: Stamp::read(value.get("resolved")),
            reopened: Stamp::read(value.get("reopened")),
            rev: number(value, "rev").unwrap_or(0),
            sent: number(value, "sent").unwrap_or(0),
            sent_at: number(value, "sentAt"),
        }
    }

    pub fn value(&self) -> Value {
        let comments = self.comments.iter().map(Comment::value).collect();
        object(vec![
            ("id", string(&self.id)),
            ("path", string(&self.path)),
            ("side", string(&self.side)),
            ("line", figure(self.line)),
            ("code", string(&self.code)),
            ("outdated", Value::Bool(self.outdated)),
            ("comments", Value::Array(comments)),
            ("resolved", Stamp::value(self.resolved.as_ref())),
            ("reopened", Stamp::value(self.reopened.as_ref())),
            ("rev", figure(self.rev)),
            ("sent", figure(self.sent)),
            ("sentAt", self.sent_at.map_or(Value::Null, figure)),
        ])
    }

    pub fn pending(&self) -> bool {
        self.resolved.is_none() && self.rev > self.sent && !self.comments.is_empty()
    }
}

pub fn read_all(card: &Value) -> Vec<Thread> {
    list(card, "threads").iter().map(Thread::read).collect()
}

pub fn values(threads: &[Thread]) -> Value {
    Value::Array(threads.iter().map(Thread::value).collect())
}
