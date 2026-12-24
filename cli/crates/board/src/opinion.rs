mod acts;
mod again;
mod alone;
mod checked;
mod entire;
mod findings;
mod mending;
mod prompts;
mod reader;
mod readers;
mod shown;

use crate::board::Board;
use crate::card::{Card, item_id};
use crate::concluding::concluded;
use crate::flow::Flow;
use crate::machine::now;
use crate::opinion::again::failed;
use crate::people::Person;
use crate::reviewing::review_choice;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks;
use crate::threads::changed;
use crate::value::{cut, figure, holds, object, set, string, text};
use encoding::sha256::sha256_hex;
use json::Value;

pub use acts::of as act;
pub use alone::cleared;
pub use findings::followed;
pub use readers::{Readers, ordered};
use shown::Part;

pub const ROUTES: [&str; 3] = [
    "POST /api/cards/:id/opinion",
    "DELETE /api/cards/:id/opinion",
    "POST /api/cards/:id/finding",
];

pub const KEY: &str = "opinion";
const RETRIED: &str = "retried";
const DIGITS: usize = 16;
const LEFT: &str = "The server stopped during the second opinion; ask again";
const LATE: &str = "the reading took too long; ask again or choose another model";
const BUSY: &str = "a second opinion is already being read; wait for it or stop it";
const WORKING: &str = "wait for the agent to finish, then ask for a second opinion";
const UNCHANGED: &str = "there are no changes to read yet";
const UNKNOWN: &str = "choose one of the models offered for the second opinion";

pub(crate) struct Reading {
    id: String,
    model: String,
    by: Person,
    alone: bool,
    tries: usize,
    diff: String,
    parts: Vec<Part>,
}

pub fn print(diff: &str) -> String {
    cut(&sha256_hex(diff.as_bytes()), DIGITS)
}

fn state(card: &Card) -> &str {
    card.0.get(KEY).map_or("", |held| text(held, "state"))
}

fn is_reading(card: &Card, opinion: &str) -> bool {
    let held = card.0.get(KEY);
    state(card) == "running" && held.is_some_and(|held| text(held, "id") == opinion)
}

pub fn reads(card: &Card) -> bool {
    state(card) == "running"
}

fn former_alone(card: &Card) -> Option<Value> {
    let held = card.0.get(KEY)?;
    let alone = holds(held.get("alone"));
    let retried = held.get(RETRIED).filter(|each| **each != Value::Null);
    let former = retried.or_else(|| held.get("former"));
    alone.then(|| former.cloned().unwrap_or(Value::Null))
}

pub fn woken(card: &mut Card) {
    if state(card) != "running" {
        return;
    }
    match former_alone(card) {
        Some(former) => card.set(KEY, former),
        None => failed(card, LEFT),
    }
}

fn who(person: &Person) -> Value {
    object(vec![
        ("id", string(&person.id)),
        ("name", string(&person.name)),
    ])
}

fn begun(card: &mut Card, reading: &Reading) -> Result<(), Refused> {
    if state(card) == "running" {
        return Err(refuse(409, BUSY));
    }
    let held = |kept: bool| card.0.get(KEY).filter(|_| kept).cloned();
    let former = held(state(card) == "done").unwrap_or(Value::Null);
    let retried = held(reading.tries > 0).unwrap_or(Value::Null);
    let review = review_choice(card) == reading.model;
    card.set(
        KEY,
        object(vec![
            ("id", string(&reading.id)),
            ("state", string("running")),
            ("model", string(&reading.model)),
            ("by", who(&reading.by)),
            ("at", figure(now())),
            ("print", string(print(&reading.diff))),
            ("alone", Value::Bool(reading.alone)),
            ("review", Value::Bool(review)),
            ("former", former),
            (RETRIED, retried),
            ("part", figure(1)),
            ("parts", figure(reading.parts.len() as u64)),
        ]),
    );
    Ok(())
}

fn finished(reading: &Reading, found: checked::Checked, cost: f64) -> Value {
    let mut opinion = object(vec![
        ("id", string(&reading.id)),
        ("state", string("done")),
        ("model", string(&reading.model)),
        ("by", who(&reading.by)),
        ("at", figure(now())),
        ("cost", Value::Number(cost)),
        ("print", string(print(&reading.diff))),
        ("left", figure(found.left as u64)),
        ("findings", Value::Array(found.findings)),
    ]);
    if !found.dropped.is_empty() {
        set(&mut opinion, "dropped", Value::Array(found.dropped));
    }
    opinion
}

impl Flow {
    fn reads(&self, id: &str, opinion: &str) -> bool {
        let card = self.store.get(id);
        card.is_some_and(|card| is_reading(&card, opinion))
    }

    fn opined(&self, id: &str, reading: &Reading) {
        let lines = changed(&reading.diff);
        let (found, cost) = self.read_all(id, reading, &lines);
        let told = [
            ("model", reading.model.clone()),
            ("cost", format!("{cost:.4}")),
            (
                "findings",
                found
                    .as_ref()
                    .map_or(String::new(), |found| found.findings.len().to_string()),
            ),
        ];
        let did = match found.is_ok() {
            true => acts::READ,
            false => acts::UNREAD,
        };
        let mut threads = Vec::new();
        let closing = self.readers.closing();
        let current = self.store.change(id, |card| {
            if !is_reading(card, &reading.id) {
                return None;
            }
            match found {
                Ok(found) => {
                    card.set(KEY, finished(reading, found, cost));
                    if !closing {
                        mending::told(card);
                        threads = alone::mends(card, reading, &lines);
                    }
                }
                Err(unread) => {
                    again::missed(card, reading, &unread);
                    unread.kept(card);
                }
            }
            Some(concluded(card))
        });
        if let Some(claim) = current.flatten() {
            self.opening(id, claim);
            let told = told.each_ref().map(|(name, value)| (*name, value.as_str()));
            self.did(id, did, &told);
            if !threads.is_empty() {
                self.mended_alone(id, &threads);
            }
        }
    }

    pub(crate) fn unread(&self, id: &str) {
        self.store.edit(id, |card| {
            if state(card) == "running" {
                let held = card.0.get(KEY);
                let former = held.and_then(|held| held.get("former")).cloned();
                card.set(KEY, former.unwrap_or(Value::Null));
            }
        });
        if let Some(pid) = self.readers.of(id) {
            self.runner.signal(pid);
        }
    }

    fn ended_reading(&self, ended: Vec<readers::Reading>, why: &str) {
        for (id, opinion, pid) in ended {
            let alone = |card: Card| former_alone(&card).is_some();
            let again = why == LEFT && self.store.get(&id).is_some_and(alone);
            if !again && self.reads(&id, &opinion) {
                self.store.change(&id, |card| failed(card, why));
            }
            self.runner.signal(pid);
        }
    }

    pub(crate) fn rest_readers(&self) {
        self.ended_reading(self.readers.late(), LATE);
    }

    pub(crate) fn close_readers(&self) {
        self.ended_reading(self.readers.close(), LEFT);
    }
}

impl Board {
    fn asked_opinion(&self, call: &Call, card: &Card) -> Told {
        let offered = self.readers(card);
        let own = self.flow.reviewer(card);
        let model = match text(&call.body, "model") {
            "" => offered.first(),
            given => offered.iter().chain(&own).find(|each| *each == given),
        };
        let model = model.ok_or_else(|| refuse(400, UNKNOWN))?.clone();
        if matches!(card.text("state"), "running" | "waiting") {
            return Err(refuse(409, WORKING));
        }
        if reads(card) {
            return Err(refuse(409, BUSY));
        }
        let postpones = |card: &mut Card| again::postponed(card, now());
        self.flow.store.changed((call.id, false), postpones);
        let diff = match card.text("worktree") {
            "" => String::new(),
            _ => tasks::changes(&self.flow.programs, card),
        };
        let parts = shown::parts(&diff);
        if parts.is_empty() {
            return Err(refuse(400, UNCHANGED));
        }
        let reading = Reading {
            id: item_id(),
            model,
            by: call.person.clone(),
            alone: false,
            tries: 0,
            diff,
            parts,
        };
        let begun = self.flow.store.edit(call.id, |held| {
            let read = state(held) == "done" && again::named(held) != again::named(card);
            (!read).then(|| begun(held, &reading)).transpose()
        });
        let begun = begun.ok_or_else(|| refuse(404, "no such task"))??;
        if begun.is_none() {
            return self.after(call, Ok(()));
        }
        self.flow.store.put(call.id);
        self.flow.background(call.id, move |flow, id| {
            flow.opined(id, &reading);
            Ok(())
        });
        self.after(call, Ok(()))
    }

    pub(crate) fn opinion_call(&self, call: &Call, card: &Card) -> Told {
        match call.route {
            "POST /api/cards/:id/opinion" => self.asked_opinion(call, card),
            "DELETE /api/cards/:id/opinion" => {
                self.flow.unread(call.id);
                self.flow.store.put(call.id);
                self.after(call, Ok(()))
            }
            _ => self.found_call(call, card),
        }
    }
}

#[cfg(test)]
mod tests;
