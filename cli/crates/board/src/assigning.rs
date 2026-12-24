use crate::card::Card;
use json::Value;

pub const PRIORITIES: [&str; 5] = ["none", "urgent", "high", "medium", "low"];
pub const HAND: &str = "hand";
pub const AGENT: &str = "agent";
const ISSUE: &str = "issue";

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

impl Card {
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

    pub fn tracked(&mut self, priority: &str) {
        if !self.is("priorityBy", HAND) {
            self.prioritize(priority, ISSUE);
        }
    }
}

#[cfg(test)]
mod tests;
