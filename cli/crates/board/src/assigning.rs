use crate::card::Card;
use crate::jira::Assigned;
use crate::roster::Known;
use crate::value::{holds, object, string, text};
use json::Value;

pub const PRIORITIES: [&str; 5] = ["none", "urgent", "high", "medium", "low"];
pub const HAND: &str = "hand";
pub const AGENT: &str = "agent";
const ISSUE: &str = "issue";
const PULL: &str = "pull";

const TRACKED: [(&str, &str); 13] = [
    ("highest", "urgent"),
    ("blocker", "urgent"),
    ("critical", "urgent"),
    ("urgent", "urgent"),
    ("high", "high"),
    ("major", "high"),
    ("medium", "medium"),
    ("normal", "medium"),
    ("low", "low"),
    ("lowest", "low"),
    ("minor", "low"),
    ("trivial", "low"),
    ("none", "none"),
];

pub fn priority_of(named: &str) -> &'static str {
    let named = named.trim().to_lowercase();
    let found = TRACKED.iter().find(|(each, _)| *each == named);
    found.map_or("none", |(_, priority)| priority)
}

pub fn asked_priority(body: &Value) -> Result<Option<&'static str>, String> {
    let Some(given) = body.get("priority") else {
        return Ok(None);
    };
    let given = given.as_str().unwrap_or_default();
    let found = PRIORITIES.into_iter().find(|priority| *priority == given);
    let why = "choose a priority: none, urgent, high, medium or low";
    found.map(Some).ok_or_else(|| why.to_string())
}

pub fn answered_priority(answer: &str) -> Option<&'static str> {
    let answer = answer.trim().to_lowercase();
    let mut named = PRIORITIES.into_iter().filter(|each| *each != "none");
    named.find(|priority| *priority == answer)
}

fn tracked_one(given: &Value, tracked: &[String]) -> Result<Option<Value>, String> {
    let name = text(given, "name");
    match tracked.iter().find(|each| *each == name) {
        Some(name) => Ok(Some(object(vec![
            ("id", string("")),
            ("name", string(name)),
        ]))),
        None => Err("that name is no longer on an issue; choose someone from the list".to_string()),
    }
}

pub fn agent() -> Value {
    object(vec![
        ("id", string(AGENT)),
        ("name", string(toolbox::brand::title())),
    ])
}

pub fn asked_assignee(
    body: &Value,
    (people, tracked): (&[Known], &[String]),
) -> Result<Option<Value>, String> {
    let id = match body.get("assignee") {
        None => return Ok(None),
        Some(Value::Null) => "",
        Some(Value::String(id)) => id.as_str(),
        Some(given @ Value::Object(_)) => return tracked_one(given, tracked),
        Some(_) => {
            let why =
                "send the assignee as a person's id, or an empty text to leave the task unassigned";
            return Err(why.to_string());
        }
    };
    if id.is_empty() {
        return Ok(Some(Value::Null));
    }
    if id == AGENT {
        return Ok(Some(agent()));
    }
    let found = people.iter().find(|known| known.id == id);
    let why = "that person is not one you can assign on this board; choose someone from the list";
    found
        .map(|known| Some(known.value()))
        .ok_or_else(|| why.to_string())
}

fn by_email<'a>(email: &str, people: &'a [Known]) -> Option<&'a Known> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') {
        return None;
    }
    let same = |known: &&Known| known.name.trim().to_lowercase() == email;
    let mut found = people.iter().filter(same);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

pub fn matched(assigned: &Assigned, people: &[Known], mine: Option<&(String, Known)>) -> Value {
    let own = mine.filter(|(account, _)| !account.is_empty() && *account == assigned.account);
    if let Some((_, known)) = own {
        return known.value();
    }
    if let Some(known) = by_email(&assigned.email, people) {
        return known.value();
    }
    match assigned.name.is_empty() {
        true => Value::Null,
        false => object(vec![("id", string("")), ("name", string(&assigned.name))]),
    }
}

impl Card {
    fn by_hand(&self, field: &str) -> bool {
        self.is(&format!("{field}By"), HAND)
    }

    pub fn assign(&mut self, assignee: Value, by: &str) {
        self.set("assignee", assignee);
        self.say("assigneeBy", by);
    }

    pub fn prioritize(&mut self, priority: &str, by: &str) {
        self.say("priority", priority);
        self.say("priorityBy", by);
    }

    pub fn suggested(&mut self, priority: Option<&str>) -> bool {
        let free = self.text("priorityBy").is_empty() && !self.is("source", "jira");
        let priority = priority.filter(|_| free);
        if let Some(priority) = priority {
            self.prioritize(priority, AGENT);
        }
        priority.is_some()
    }

    pub fn tracked(&mut self, assignee: Value, priority: &str) {
        if !self.by_hand("assignee") {
            match (holds(Some(&assignee)), self.is("assigneeBy", PULL)) {
                (true, _) => self.assign(assignee, ISSUE),
                (false, false) => self.assign(Value::Null, ""),
                (false, true) => {}
            }
        }
        if !self.by_hand("priority") {
            self.prioritize(priority, ISSUE);
        }
    }

    pub fn opened_by(&mut self, opener: Option<Known>) {
        if self.by_hand("assignee") || holds(self.0.get("assignee")) {
            return;
        }
        if let Some(opener) = opener {
            self.assign(opener.value(), PULL);
        }
    }
}

#[cfg(test)]
mod tests;
