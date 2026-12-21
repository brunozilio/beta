use crate::board::Board;
use crate::card::Card;
use crate::routes::{Call, Told, refuse};
use crate::value::{cut, list, object, string, text};
use json::Value;

pub const PROBLEM: usize = 2_000;
pub const CRITERION: usize = 500;
pub const CRITERIA: usize = 20;
pub const HAND: &str = "hand";
const ISSUE: &str = "issue";
const BAD: &str = "send the brief as a problem of up to 2000 characters and at most 20 criteria of up to 500 characters each";
const NAMES: [&str; 3] = ["acceptance", "criteri", "aceite"];

fn criterion(text: &str, done: bool) -> Value {
    object(vec![
        ("text", string(cut(text.trim(), CRITERION))),
        ("done", Value::Bool(done)),
    ])
}

fn brief(problem: &str, criteria: Vec<Value>) -> Value {
    object(vec![
        ("problem", string(cut(problem.trim(), PROBLEM))),
        ("criteria", Value::Array(criteria)),
    ])
}

fn one(given: &Value) -> Result<Option<Value>, String> {
    let words = given.get("text").and_then(Value::as_str).ok_or(BAD)?;
    let done = match given.get("done") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(done)) => *done,
        Some(_) => return Err(BAD.to_string()),
    };
    if words.chars().count() > CRITERION {
        return Err(BAD.to_string());
    }
    Ok((!words.trim().is_empty()).then(|| criterion(words, done)))
}

pub fn asked(body: &Value) -> Result<Value, String> {
    let problem = body.get("problem").and_then(Value::as_str).ok_or(BAD)?;
    let given = body.get("criteria").and_then(Value::as_array).ok_or(BAD)?;
    if problem.chars().count() > PROBLEM || given.len() > CRITERIA {
        return Err(BAD.to_string());
    }
    let criteria: Result<Vec<Option<Value>>, String> = given.iter().map(one).collect();
    Ok(brief(problem, criteria?.into_iter().flatten().collect()))
}

fn listed(line: &str) -> Option<(&str, bool)> {
    let line = line.trim();
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let numbered = (digits > 0)
        .then(|| line[digits..].strip_prefix(". "))
        .flatten();
    let rest = ["- ", "* ", "• "]
        .iter()
        .find_map(|start| line.strip_prefix(start));
    let rest = rest.or(numbered)?.trim();
    for (mark, done) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
        if let Some(after) = rest.strip_prefix(mark) {
            return Some((after.trim(), done));
        }
    }
    Some((rest, false))
}

fn checked(line: &str) -> Option<(&str, bool)> {
    let flat = line.trim().trim_start_matches(['-', '*', ' ']);
    let marked = ["[ ]", "[x]", "[X]"]
        .iter()
        .any(|mark| flat.starts_with(mark));
    marked.then(|| listed(line)).flatten()
}

fn heads(line: &str) -> bool {
    let bare = line
        .trim()
        .trim_matches(|each: char| "#*_: ".contains(each));
    let lowered = bare.to_lowercase();
    bare.len() < 40 && (NAMES.iter().any(|name| lowered.contains(name)) || lowered == "ac")
}

fn first_paragraph<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let plain = |line: &&str| !line.trim().starts_with('#') && listed(line).is_none();
    let mut lines = lines.skip_while(|line| line.trim().is_empty() || !plain(line));
    let taken = lines
        .by_ref()
        .take_while(|line| !line.trim().is_empty() && plain(line));
    taken.map(str::trim).collect::<Vec<_>>().join(" ")
}

pub fn parsed(description: &str) -> Value {
    let lines: Vec<&str> = description.lines().collect();
    let made = |found: Vec<(&str, bool)>| {
        let kept = found.into_iter().filter(|(text, _)| !text.is_empty());
        kept.take(CRITERIA)
            .map(|(text, done)| criterion(text, done))
            .collect()
    };
    let Some(at) = lines.iter().position(|line| heads(line)) else {
        let found = lines.iter().filter_map(|line| checked(line)).collect();
        return brief(&first_paragraph(lines.iter().copied()), made(found));
    };
    let after = lines[at + 1..]
        .iter()
        .skip_while(|line| line.trim().is_empty());
    let items = after.take_while(|line| listed(line).is_some() || line.trim().is_empty());
    let found = items.filter_map(|line| listed(line)).collect();
    brief(&first_paragraph(lines[..at].iter().copied()), made(found))
}

pub fn from_issue(card: &mut Card) {
    let description = card.text("description").trim().to_string();
    if !card.text("briefBy").is_empty() || description.is_empty() {
        return;
    }
    card.set("brief", parsed(&description));
    card.say("briefBy", ISSUE);
}

pub fn criteria(card: &Card) -> Vec<(String, bool)> {
    let brief = card.0.get("brief").unwrap_or(&Value::Null);
    let each = |one: &Value| {
        (
            text(one, "text").to_string(),
            one.get("done") == Some(&Value::Bool(true)),
        )
    };
    list(brief, "criteria").iter().map(each).collect()
}

impl Board {
    pub(crate) fn briefed(&self, call: &Call) -> Told {
        let brief = asked(&call.body).map_err(|why| refuse(400, &why))?;
        self.flow.store.change(call.id, |card| {
            card.set("brief", brief);
            card.say("briefBy", HAND);
        });
        let card = self.flow.store.get(call.id);
        card.map(|card| card.0)
            .ok_or_else(|| refuse(404, "no such task"))
    }
}

#[cfg(test)]
mod tests;
