use crate::projects::Project;
use crate::prompts::NOTED;
use crate::remembering::Fact;
use crate::value::{figure, list, object, set, string, text, whole};
use json::Value;

const FIELD: &str = "notes";
const LAST: &str = "lastNote";
const CONTEXT: &str = "context";
const ALL: usize = 20_000;

fn number(note: &Value) -> u64 {
    whole(note, "id").map_or(0, i64::unsigned_abs)
}

fn known(notes: &[Value], fact: &str) -> bool {
    let fact = fact.to_lowercase();
    let holds = |note: &Value| text(note, "text").to_lowercase().contains(&fact);
    notes.iter().any(holds)
}

fn bounded(notes: &mut Vec<Value>) {
    let long = |note: &Value| text(note, "text").chars().count();
    let mut all: usize = notes.iter().map(long).sum();
    while all > ALL && !notes.is_empty() {
        all -= long(&notes.remove(0));
    }
}

pub fn settled(project: &mut Value, facts: &[Fact]) -> bool {
    let before = list(project, FIELD).to_vec();
    let mut notes = before.clone();
    let mut last = whole(project, LAST).map_or(0, i64::unsigned_abs);
    for fact in facts {
        if let Some(replaced) = fact.note {
            notes.retain(|note| number(note) != replaced);
        }
        if fact.text.is_empty() || known(&notes, &fact.text) {
            continue;
        }
        last += 1;
        notes.push(object(vec![
            ("id", figure(last)),
            ("text", string(&fact.text)),
        ]));
    }
    bounded(&mut notes);
    let changed = notes != before;
    if changed {
        set(project, FIELD, Value::Array(notes));
        set(project, LAST, figure(last));
    }
    changed
}

pub fn taken_out(project: &mut Value) -> bool {
    let context = text(project, CONTEXT).to_string();
    let noted = |line: &&str| line.starts_with(NOTED);
    let facts = context.lines().filter(noted);
    let facts = facts.map(|line| Fact::new(line[NOTED.len()..].trim()));
    let facts: Vec<Fact> = facts.collect();
    if facts.is_empty() {
        return false;
    }
    settled(project, &facts);
    let own: Vec<&str> = context.lines().filter(|line| !noted(line)).collect();
    set(project, CONTEXT, string(own.join("\n").trim_end()));
    true
}

pub fn listed(project: &Project) -> String {
    let notes = list(&project.0, FIELD).iter();
    let lines = notes.map(|note| format!("{}. {}", number(note), text(note, "text")));
    lines.collect::<Vec<_>>().join("\n")
}

pub fn hidden(mut project: Value) -> Value {
    if let Value::Object(fields) = &mut project {
        fields.retain(|(name, _)| name != FIELD && name != LAST);
    }
    project
}

#[cfg(test)]
mod tests;
