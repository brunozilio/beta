use crate::card::Card;
use json::Value;

pub const PRIORITIES: [&str; 4] = ["urgent", "high", "medium", "low"];
pub const USUAL: &str = "medium";
pub const HAND: &str = "hand";
pub const AGENT: &str = "agent";
const ISSUE: &str = "issue";

const TRACKED: [(&str, &str); 12] = [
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
];

pub const TYPES: [&str; 3] = ["bug", "feature", "task"];
pub const TYPE: &str = "taskType";
const TYPED_BY: &str = "taskTypeBy";

const ISSUES: [(&str, &str); 18] = [
    ("bug", "bug"),
    ("defect", "bug"),
    ("defeito", "bug"),
    ("error", "bug"),
    ("erro", "bug"),
    ("incident", "bug"),
    ("incidente", "bug"),
    ("story", "feature"),
    ("user story", "feature"),
    ("história", "feature"),
    ("epic", "feature"),
    ("épico", "feature"),
    ("feature", "feature"),
    ("new feature", "feature"),
    ("nova funcionalidade", "feature"),
    ("improvement", "feature"),
    ("enhancement", "feature"),
    ("melhoria", "feature"),
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    priority: Option<&'static str>,
    sort: Option<&'static str>,
}

pub fn chosen(body: &Value) -> Result<Chosen, String> {
    Ok(Chosen {
        priority: asked_priority(body)?,
        sort: asked_type(body)?,
    })
}

pub fn type_of(named: &str) -> &'static str {
    let named = named.trim().to_lowercase();
    let found = ISSUES.iter().find(|(each, _)| *each == named);
    found.map_or("task", |(_, sort)| sort)
}

fn asked_type(body: &Value) -> Result<Option<&'static str>, String> {
    let Some(given) = body.get(TYPE) else {
        return Ok(None);
    };
    let given = given.as_str().unwrap_or_default();
    let found = TYPES.into_iter().find(|sort| *sort == given);
    let why = "choose a task type: bug, feature or task";
    found.map(Some).ok_or_else(|| why.to_string())
}

pub fn answered_type(answer: &str) -> Option<&'static str> {
    let answer = answer.trim().to_lowercase();
    TYPES.into_iter().find(|sort| *sort == answer)
}

pub fn priority_of(named: &str) -> &'static str {
    let named = named.trim().to_lowercase();
    let found = TRACKED.iter().find(|(each, _)| *each == named);
    found.map_or(USUAL, |(_, priority)| priority)
}

fn asked_priority(body: &Value) -> Result<Option<&'static str>, String> {
    let Some(given) = body.get("priority") else {
        return Ok(None);
    };
    let given = given.as_str().unwrap_or_default();
    let found = PRIORITIES.into_iter().find(|priority| *priority == given);
    let why = "choose a priority: urgent, high, medium or low";
    found.map(Some).ok_or_else(|| why.to_string())
}

pub fn answered_priority(answer: &str) -> Option<&'static str> {
    let answer = answer.trim().to_lowercase();
    PRIORITIES.into_iter().find(|priority| *priority == answer)
}

impl Card {
    pub fn prioritize(&mut self, priority: &str, by: &str) {
        self.say("priority", priority);
        self.say("priorityBy", by);
    }

    pub fn unranked(&self) -> bool {
        !PRIORITIES.contains(&self.text("priority"))
    }

    pub fn usual(&mut self) {
        if self.unranked() {
            self.say("priority", USUAL);
        }
    }

    pub fn sort(&mut self, sort: &str, by: &str) {
        self.say(TYPE, sort);
        self.say(TYPED_BY, by);
    }

    pub fn choose(&mut self, chosen: &Chosen) {
        if let Some(priority) = chosen.priority {
            self.prioritize(priority, HAND);
        }
        if let Some(sort) = chosen.sort {
            self.sort(sort, HAND);
        }
    }

    fn open(&self, by: &str) -> bool {
        self.text(by).is_empty() && !self.is("source", "jira")
    }

    pub fn unclassified(&self) -> bool {
        self.open("priorityBy") || self.open(TYPED_BY)
    }

    pub fn suggested(&mut self, priority: Option<&str>) -> bool {
        let priority = priority.filter(|_| self.open("priorityBy"));
        if let Some(priority) = priority {
            self.prioritize(priority, AGENT);
        }
        priority.is_some()
    }

    pub fn suggested_type(&mut self, sort: Option<&str>) -> bool {
        let sort = sort.filter(|_| self.open(TYPED_BY));
        if let Some(sort) = sort {
            self.sort(sort, AGENT);
        }
        sort.is_some()
    }

    pub fn tracked(&mut self, priority: &str, sort: &str) {
        if !self.is("priorityBy", HAND) {
            self.prioritize(priority, ISSUE);
        }
        if !self.is(TYPED_BY, HAND) {
            self.sort(sort, ISSUE);
        }
    }
}

#[cfg(test)]
mod tests;
