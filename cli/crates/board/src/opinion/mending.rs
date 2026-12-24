use crate::card::{Card, item};
use crate::flow::Flow;
use crate::opinion::KEY;
use crate::opinion::acts::MENDED;
use crate::opinion::checked::SERIOUS;
use crate::opinion::findings::followed;
use crate::people::Person;
use crate::value::{figure, holds, list, set, text, whole, within};
use json::Value;

pub const REVIEW: &str = "review";
pub const ROUNDS: usize = 3;
pub const LOOP: usize = 6;
const CARRIED: usize = 24;
const FINDINGS: &str = "findings";
const STOPPED: &str = "stopped";
const OPINION: &str = "opinion";
const ALONE: &str = "alone";
const HAND: &str = "hand";

fn held(card: &Card) -> &Value {
    card.0.get(KEY).unwrap_or(&Value::Null)
}

fn open(finding: &&Value) -> bool {
    text(finding, "state") == "open" && !holds(finding.get("gone"))
}

fn same(one: &Value, other: &Value) -> bool {
    let place = |each: &Value| (text(each, "side").to_string(), whole(each, "line"));
    text(one, "path") == text(other, "path")
        && (text(one, "title") == text(other, "title") || place(one) == place(other))
}

fn carries(card: &mut Card, diff: &str) {
    let last = card.items().iter().rev();
    let mut last = last.filter(|item| text(item, "kind") == REVIEW);
    let left = last.next().map_or(&[][..], |item| list(item, FINDINGS));
    let left: Vec<Value> = left.iter().filter(open).cloned().collect();
    let fresh = list(held(card), FINDINGS).to_vec();
    if left.is_empty() {
        return;
    }
    let keeps = |card: &mut Card, all: Vec<Value>| {
        if let Some(opinion) = within(&mut card.0, KEY) {
            set(opinion, FINDINGS, Value::Array(all));
        }
    };
    keeps(card, left);
    followed(card, diff);
    let left = list(held(card), FINDINGS).to_vec();
    let left = left.into_iter().filter(|each| open(&each));
    let left = left.filter(|each| !fresh.iter().any(|one| same(one, each)));
    let mut all = fresh.clone();
    all.extend(left);
    all.truncate(CARRIED);
    keeps(card, all);
}

pub fn told(card: &mut Card, diff: &str) {
    carries(card, diff);
    let opinion = held(card);
    let field = |name: &str| opinion.get(name).cloned().unwrap_or(Value::Null);
    let fields = vec![
        (OPINION, field("id")),
        ("model", field("model")),
        ("by", field("by")),
        ("print", field("print")),
        (
            "left",
            figure(whole(opinion, "left").unwrap_or(0).unsigned_abs()),
        ),
        (FINDINGS, field(FINDINGS)),
    ];
    card.push(item(REVIEW, fields));
}

fn latest(card: &mut Card, work: impl FnOnce(&mut Value)) {
    let id = text(held(card), "id").to_string();
    card.items_with(|items| {
        let own = |item: &&mut Value| text(item, "kind") == REVIEW && text(item, OPINION) == id;
        if let Some(found) = items.iter_mut().rev().find(own) {
            work(found);
        }
    });
}

pub fn mirrored(card: &mut Card) {
    let findings = held(card).get(FINDINGS).cloned();
    if let Some(findings) = findings {
        latest(card, |item| set(item, FINDINGS, findings));
    }
}

pub fn sent(card: &mut Card, by: &Person) {
    let name = match *by == Person::server() {
        true => ALONE,
        false => HAND,
    };
    latest(card, |item| set(item, name, Value::Bool(true)));
}

pub fn serious(finding: &Value) -> bool {
    finding.get(SERIOUS) != Some(&Value::Bool(false))
}

pub fn wanted(card: &Card) -> fn(&Value) -> bool {
    match rounds(card) < ROUNDS {
        true => |_| true,
        false => serious,
    }
}

pub fn stops(card: &mut Card) -> bool {
    let stops = rounds(card) >= LOOP;
    if stops && list(held(card), FINDINGS).iter().any(|each| open(&each)) {
        latest(card, |item| set(item, STOPPED, figure(LOOP as u64)));
    }
    stops
}

fn alone(item: &&Value) -> bool {
    !matches!(text(item, "kind"), "user" | "verdict") && !holds(item.get(HAND))
}

pub fn stopped(card: &Card) -> Option<(i64, Vec<&Value>)> {
    let mut since = card.items().iter().rev().take_while(alone);
    let last = since.find(|item| text(item, "kind") == REVIEW)?;
    let after = whole(last, STOPPED)?;
    let left: Vec<&Value> = list(last, FINDINGS).iter().filter(open).collect();
    (!left.is_empty()).then_some((after, left))
}

fn rounds(card: &Card) -> usize {
    let since = card.items().iter().rev().take_while(alone);
    since.filter(|item| holds(item.get(ALONE))).count()
}

impl Flow {
    pub(crate) fn mended_alone(&self, id: &str, threads: &[String]) {
        let server = Person::server();
        match self.hands(id, threads, &server) {
            Ok(()) => self.did(id, MENDED, &[(FINDINGS, &threads.len().to_string())]),
            Err(why) => self.note(id, &why),
        }
    }
}

#[cfg(test)]
mod tests;
