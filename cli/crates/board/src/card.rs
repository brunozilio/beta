use crate::asks::halted;
use crate::clock;
use crate::fixing::settling;
use crate::lanes;
use crate::machine::now;
use crate::repeating::{FIELD, repeats};
use crate::rework;
use crate::settling::{NAMED, STAGED};
use crate::stays;
use crate::value::{figure, list, object, set, string, text, within};
use json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

pub const COLUMNS: [&str; 5] = ["backlog", "planning", "working", "review", "done"];
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub const LEFT: &str = "The server stopped while the agent was working; send a message to carry on";

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq)]
pub struct Card(pub Value);

fn short(mut number: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((number % 36) as u32, 36).unwrap_or('0'));
        number /= 36;
        if number == 0 {
            break;
        }
    }
    digits.into_iter().rev().collect()
}

pub fn item_id() -> String {
    let count = COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
    format!("{}-{}", short(now()), short(count))
}

pub fn item(kind: &str, fields: Vec<(&str, Value)>) -> Value {
    let mut all = vec![("id", string(item_id())), ("kind", string(kind))];
    all.extend(fields);
    all.push(("at", figure(now())));
    object(all)
}

pub fn spoken(kind: &str, words: &str) -> Value {
    item(kind, vec![("text", string(words))])
}

pub fn mode_for(column: &str) -> &'static str {
    match column {
        "working" => "accept_edits",
        "review" | "done" => "default",
        _ => "plan",
    }
}

impl Card {
    pub fn blank(id: &str, fields: Vec<(&str, Value)>) -> Card {
        let empty = |name| (name, string(""));
        let at = figure(now());
        let mut card = Card(object(vec![
            ("id", string(id)),
            empty("key"),
            empty("title"),
            empty("description"),
            ("source", string("local")),
            empty("link"),
            empty("issueType"),
            empty("jiraStatus"),
            empty("repo"),
            empty("project"),
            ("column", string("backlog")),
            ("state", string("idle")),
            ("mode", string("plan")),
            empty("effort"),
            empty("branch"),
            empty("worktree"),
            empty("base"),
            empty("plan"),
            ("planState", string("none")),
            empty("session"),
            ("allowEdits", Value::Bool(false)),
            ("pull", Value::Null),
            ("priority", string("none")),
            empty("priorityBy"),
            empty("taskType"),
            empty("taskTypeBy"),
            ("items", Value::Array(Vec::new())),
            (clock::FIELD, clock::first()),
            (STAGED, Value::Bool(true)),
            (NAMED, Value::Bool(true)),
            ("added", figure(0)),
            ("removed", figure(0)),
            ("createdAt", at.clone()),
            ("updatedAt", at),
        ]));
        for (name, value) in fields {
            card.set(name, value);
        }
        let stays = stays::first(card.text("column"), now());
        card.set("stays", stays);
        card
    }

    pub fn light(&self) -> Card {
        let Value::Object(fields) = &self.0 else {
            return self.clone();
        };
        let kept = fields.iter().filter(|(name, _)| name != "items");
        Card(Value::Object(kept.cloned().collect()))
    }

    pub fn id(&self) -> &str {
        self.text("id")
    }

    pub fn text(&self, name: &str) -> &str {
        text(&self.0, name)
    }

    pub fn is(&self, name: &str, wanted: &str) -> bool {
        self.text(name) == wanted
    }

    pub fn set(&mut self, name: &str, value: Value) {
        if name == "column" && value.as_str() != Some(self.text("column")) {
            lanes::left(self);
            rework::forgotten(self);
        }
        self.kept_waiting(name, value);
    }

    pub fn kept_waiting(&mut self, name: &str, value: Value) {
        if name == "column" {
            stays::moved(&mut self.0, value.as_str().unwrap_or(""), now());
        }
        if name == "state" {
            clock::turned(&mut self.0, value.as_str().unwrap_or(""), now());
        }
        set(&mut self.0, name, value);
    }

    pub fn say(&mut self, name: &str, words: &str) {
        self.set(name, string(words));
    }

    pub fn works(&self) -> bool {
        self.is("state", "running")
            || (self.is("state", "waiting") && halted(self))
            || settling(self)
    }

    pub fn allows_edits(&self) -> bool {
        self.0.get("allowEdits") == Some(&Value::Bool(true))
    }

    pub fn updated(&self) -> f64 {
        let at = self.0.get("updatedAt").and_then(Value::as_f64);
        at.unwrap_or(0.0)
    }

    pub fn items(&self) -> &[Value] {
        list(&self.0, "items")
    }

    pub fn items_with<T>(&mut self, work: impl FnOnce(&mut Vec<Value>) -> T) -> T {
        let held = within(&mut self.0, "items");
        let mut items = match held.map(|items| std::mem::replace(items, Value::Null)) {
            Some(Value::Array(items)) => items,
            _ => Vec::new(),
        };
        let done = work(&mut items);
        if let Some(count) = repeats(&items) {
            self.set(FIELD, figure(count));
        }
        self.set("items", Value::Array(items));
        done
    }

    pub fn mark(&mut self, id: &str, status: &str, answer: Option<&str>) -> bool {
        self.items_with(|items| {
            let same = |each: &&mut Value| text(each, "id") == id && text(each, "status") != status;
            let Some(found) = items.iter_mut().find(same) else {
                return false;
            };
            set(found, "status", string(status));
            if let Some(answer) = answer {
                set(found, "answer", string(answer));
            }
            true
        })
    }

    pub fn sign(&mut self, id: &str, fields: Vec<(&str, Value)>) {
        self.items_with(|items| {
            let mut own = items.iter_mut().filter(|each| text(each, "id") == id);
            if let Some(found) = own.next() {
                for (name, value) in fields {
                    set(found, name, value);
                }
            }
        });
    }

    pub fn push(&mut self, item: Value) {
        self.items_with(|items| items.push(item));
    }
}

#[cfg(test)]
mod tests;
