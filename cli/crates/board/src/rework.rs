use crate::begins::Kind;
use crate::card::Card;
use crate::lanes::{BUILD, queued, waiting_in, waits};
use crate::machine::Programs;
use crate::making::made;
use crate::opinion::print;
use crate::resuming::building;
use crate::reviving::outgrown;
use crate::runner::commanded;
use crate::starting::starts;
use crate::stays;
use crate::store::Store;
use crate::tasks::{self, trees_of};
use crate::value::{holds, object, set, string, text, within};
use json::Value;

const KEPT: &str = "rework";
const WORKED: &str = "worked";
const STOPPED: &str = "stopped";
const PRINT: &str = "print";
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

fn unstarted(card: &Card) -> bool {
    record(card).is_some_and(|held| held.get(PRINT).is_none())
}

fn behind(card: &Card) -> bool {
    let piece = matches!(card.text("column"), REVIEW | DONE) && made(card).is_some();
    piece || leaves(card)
}

pub fn awaits(card: &Card) -> bool {
    let says = |held: &Value| Kind::read(held) == Kind::Say && !commanded(text(held, "text"));
    waiting_in(card, BUILD) && behind(card) && waits(card).is_some_and(says)
}

pub fn left_waiting(card: &mut Card) {
    if awaits(card) {
        left(card);
    }
}

pub fn delivered(card: &mut Card) {
    let waits = record(card).is_some() && card.is("column", BUILD) && queued(card);
    if !waits {
        card.say("column", REVIEW);
    }
}

fn left(card: &mut Card) {
    if behind(card) {
        let from = card.text("column").to_string();
        card.kept_waiting("column", string(BUILD));
        card.set(KEPT, object(vec![("from", string(from))]));
    }
}

pub fn unwaited(card: &mut Card) {
    if unstarted(card) && card.is("column", BUILD) {
        let from = record(card).map_or("", |held| text(held, "from"));
        let from = from.to_string();
        settled(card, &from);
    }
}

fn settled(card: &mut Card, column: &str) {
    if column == DONE {
        stays::visited(&mut card.0);
    }
    card.say("column", column);
}

pub fn departs(store: &Store, programs: &Programs, id: &str) {
    worked(store, id, false);
    noted(store, id, (STOPPED, false));
    let begins = |card: &Card| leaves(card) || unstarted(card);
    let Some(card) = store.get(id).filter(begins) else {
        return;
    };
    let seen = match card.is("column", DONE) || left_done(&card) {
        true => print(&tasks::changes(programs, &card)),
        false => String::new(),
    };
    store.change(id, |card| {
        left(card);
        if unstarted(card)
            && let Some(held) = within(&mut card.0, KEPT)
        {
            set(held, PRINT, string(&seen));
        }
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
            let seen = record(&card).map_or("", |held| text(held, PRINT));
            (print(&tasks::changes(programs, &card)) == seen).then_some(DONE)
        }
    };
    let done = store.change(id, |card| {
        if !returning(card) {
            return false;
        }
        match back {
            Some(column) => settled(card, column),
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
