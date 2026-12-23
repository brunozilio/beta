use crate::card::Card;
use crate::lanes::{BUILD, queued};
use crate::machine::Programs;
use crate::opinion::print;
use crate::resuming::building;
use crate::starting::starts;
use crate::store::Store;
use crate::tasks::{self, trees_of};
use crate::value::{object, set, string, text};
use json::Value;

const KEPT: &str = "rework";
const REVIEW: &str = "review";
const DONE: &str = "done";

fn record(card: &Card) -> Option<&Value> {
    card.0.get(KEPT).filter(|held| **held != Value::Null)
}

pub fn left_done(card: &Card) -> bool {
    record(card).is_some_and(|held| text(held, "from") == DONE)
}

pub fn forgotten(card: &mut Card) {
    if record(card).is_some() {
        set(&mut card.0, KEPT, Value::Null);
    }
}

fn leaves(card: &Card) -> bool {
    matches!(card.text("column"), REVIEW | DONE) && building(card)
}

fn returning(card: &Card) -> bool {
    let busy = matches!(card.text("state"), "running" | "waiting");
    record(card).is_some() && card.is("column", BUILD) && !busy && !queued(card) && !starts(card)
}

fn merged(card: &Card) -> bool {
    let trees = trees_of(card);
    let mut pulls = trees
        .iter()
        .filter_map(|tree| tree.get("pull"))
        .filter(|pull| **pull != Value::Null)
        .peekable();
    pulls.peek().is_some() && pulls.all(|pull| text(pull, "state") == "MERGED")
}

pub fn departs(store: &Store, programs: &Programs, id: &str) {
    let Some(card) = store.get(id).filter(leaves) else {
        return;
    };
    let seen = match card.is("column", DONE) {
        true => print(&tasks::changes(programs, &card)),
        false => String::new(),
    };
    store.change(id, |card| {
        if !leaves(card) {
            return;
        }
        let from = card.text("column").to_string();
        card.say("column", BUILD);
        let held = vec![("from", string(from)), ("print", string(&seen))];
        card.set(KEPT, object(held));
    });
}

pub fn returns(store: &Store, programs: &Programs, id: &str) {
    let Some(card) = store.get(id).filter(returning) else {
        return;
    };
    let back = match left_done(&card) {
        false => Some(REVIEW),
        true if merged(&card) => Some(DONE),
        true => {
            let seen = record(&card).map_or("", |held| text(held, "print"));
            (print(&tasks::changes(programs, &card)) == seen).then_some(DONE)
        }
    };
    store.change(id, |card| {
        if !returning(card) {
            return;
        }
        match back {
            Some(column) => card.say("column", column),
            None => forgotten(card),
        }
    });
}

#[cfg(test)]
mod tests;
