use crate::card::{Card, item};
use crate::flow::Flow;
use crate::opinion::KEY;
use crate::opinion::acts::MENDED;
use crate::people::Person;
use crate::value::{figure, holds, list, set, text, whole};
use json::Value;

pub const REVIEW: &str = "review";
pub const ROUNDS: usize = 2;
const OPINION: &str = "opinion";
const ALONE: &str = "alone";
const HAND: &str = "hand";

fn held(card: &Card) -> &Value {
    card.0.get(KEY).unwrap_or(&Value::Null)
}

pub fn told(card: &mut Card) {
    let opinion = held(card);
    let field = |name: &str| opinion.get(name).cloned().unwrap_or(Value::Null);
    let skipped = list(opinion, "skipped").len() as u64;
    let fields = vec![
        (OPINION, field("id")),
        ("model", field("model")),
        ("by", field("by")),
        ("print", field("print")),
        (
            "left",
            figure(whole(opinion, "left").unwrap_or(0).unsigned_abs()),
        ),
        ("skipped", figure(skipped)),
        ("findings", field("findings")),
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
    let findings = held(card).get("findings").cloned();
    if let Some(findings) = findings {
        latest(card, |item| set(item, "findings", findings));
    }
}

pub fn sent(card: &mut Card, by: &Person) {
    let name = match *by == Person::server() {
        true => ALONE,
        false => HAND,
    };
    latest(card, |item| set(item, name, Value::Bool(true)));
}

pub fn spent(card: &Card) -> bool {
    let person =
        |item: &&Value| !matches!(text(item, "kind"), "user" | "verdict") && !holds(item.get(HAND));
    let since = card.items().iter().rev().take_while(person);
    since.filter(|item| holds(item.get(ALONE))).count() >= ROUNDS
}

impl Flow {
    pub(crate) fn mended_alone(&self, id: &str, threads: &[String]) {
        let server = Person::server();
        match self.hands(id, threads, &server) {
            Ok(()) => self.did(id, MENDED, &[("findings", &threads.len().to_string())]),
            Err(why) => self.note(id, &why),
        }
    }
}

#[cfg(test)]
mod tests;
