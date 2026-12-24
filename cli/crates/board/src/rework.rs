use crate::card::Card;
use crate::lanes::{BUILD, queued};
use crate::machine::Programs;
use crate::opinion::print;
use crate::resuming::building;
use crate::reviving::outgrown;
use crate::starting::starts;
use crate::stays;
use crate::store::Store;
use crate::tasks::{self, trees_of};
use crate::value::{holds, object, set, string, text, within};
use json::Value;

const KEPT: &str = "rework";
const WORKED: &str = "worked";
const STOPPED: &str = "stopped";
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

pub fn rested(card: &Card) -> bool {
    let busy = matches!(card.text("state"), "running" | "waiting");
    let well = record(card).is_none() || has_worked(card);
    well && !busy && !queued(card) && !starts(card)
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

fn noted(store: &Store, id: &str, (name, value): (&str, bool)) {
    store.changed((id, false), |card| {
        if let Some(held) = within(&mut card.0, KEPT).filter(|held| **held != Value::Null) {
            set(held, name, Value::Bool(value));
        }
    });
}

pub fn worked(store: &Store, id: &str, well: bool) {
    noted(store, id, (WORKED, well));
}

pub fn stopped(store: &Store, id: &str) {
    noted(store, id, (STOPPED, true));
}

pub fn resumed(store: &Store, id: &str) {
    noted(store, id, (STOPPED, false));
}

pub fn was_stopped(card: &Card) -> bool {
    record(card).is_some_and(|held| holds(held.get(STOPPED)))
}

pub fn cut_short(store: &Store, id: &str) -> bool {
    let stopped = store.get(id).is_some_and(|card| was_stopped(&card));
    if stopped {
        worked(store, id, false);
    }
    stopped
}

fn has_worked(card: &Card) -> bool {
    record(card).is_some_and(|held| holds(held.get(WORKED)))
}

pub fn ended(store: &Store, programs: &Programs, id: &str) -> bool {
    let due = store.get(id).is_some_and(|card| has_worked(&card));
    due && returns(store, programs, id)
}

pub fn departs(store: &Store, programs: &Programs, id: &str) {
    worked(store, id, false);
    noted(store, id, (STOPPED, false));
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
        card.kept_waiting("column", string(BUILD));
        let held = vec![("from", string(from)), ("print", string(&seen))];
        card.set(KEPT, object(held));
    });
}

pub fn returns(store: &Store, programs: &Programs, id: &str) -> bool {
    let Some(card) = store.get(id).filter(returning) else {
        return false;
    };
    let back = match left_done(&card) {
        false => Some(REVIEW),
        true if merged(&card) => Some(DONE),
        true => {
            let seen = record(&card).map_or("", |held| text(held, "print"));
            (print(&tasks::changes(programs, &card)) == seen).then_some(DONE)
        }
    };
    let done = store.change(id, |card| {
        if !returning(card) {
            return false;
        }
        match back {
            Some(column) => {
                if column == DONE {
                    stays::visited(&mut card.0);
                }
                card.say("column", column);
            }
            None => {
                forgotten(card);
                outgrown(card);
            }
        }
        true
    });
    done == Some(true)
}

pub fn restores(store: &Store, id: &str) {
    store.change(id, |card| {
        if !returning(card) {
            return;
        }
        let from = record(card).map(|held| text(held, "from").to_string());
        if let Some(from) = from {
            card.say("column", &from);
        }
    });
}

#[cfg(test)]
mod tests;
