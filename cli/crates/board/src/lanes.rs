use crate::asks::pending;
use crate::begins::{Kind, Work};
use crate::card::Card;
use crate::crew::{Place, busy, picked};
use crate::due::delivering;
use crate::events::pending_dialog;
use crate::machine::now;
use crate::people::Person;
use crate::queue::author;
use crate::rework::behind;
use crate::runner::commanded;
use crate::starting;
use crate::value::{holds, set, string, text, whole, within};
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

mod gate;
mod limits;
mod serving;

pub use limits::{BUILD, LANES, Limits, MOST, PLAN, lane_of, placed};

const FIELD: &str = "lane";
const FULL: &str = "full";
const PAUSED: &str = "paused";

#[derive(Clone, Copy, PartialEq, Eq)]
struct Standing {
    place: i64,
    full: bool,
    paused: bool,
}

pub struct Held {
    limits: Limits,
    told: Value,
    closed: bool,
    paused: bool,
    full: bool,
}

pub struct Lanes {
    data: PathBuf,
    held: Mutex<Held>,
}

#[derive(Default, Clone, Copy)]
struct Load {
    working: usize,
    queued: usize,
}

fn waits(card: &Card) -> Option<&Value> {
    card.0.get(FIELD).filter(|held| **held != Value::Null)
}

pub fn queued(card: &Card) -> bool {
    waits(card).is_some()
}

fn since(card: &Card) -> Option<i64> {
    waits(card).and_then(|held| whole(held, "at"))
}

fn due(held: &Value) -> bool {
    whole(held, "after").is_none_or(|after| after as u64 <= now())
}

fn waiting_in(card: &Card, lane: &str) -> bool {
    let waits = waits(card).is_some_and(|held| text(held, "name") == lane && due(held));
    waits && !delivering(card)
}

fn told_to_build(card: &Card) -> bool {
    let message = |held: &Value| Kind::read(held) == Kind::Say && !commanded(text(held, "text"));
    waiting_in(card, BUILD) && behind(card) && waits(card).is_some_and(message)
}

pub fn left(card: &mut Card) -> bool {
    let Some(held) = waits(card) else {
        return false;
    };
    let words = Work::read(held).words();
    let pictures = Work::read(held).images;
    card.set(FIELD, Value::Null);
    starting::missed(card, (&words, &pictures));
    true
}

fn load(cards: &[Card], lane: &str, but: &str) -> Load {
    let others = cards.iter().filter(|card| card.id() != but);
    others.fold(Load::default(), |mut load, card| {
        load.working += usize::from(placed(card) == Some(lane));
        load.queued += usize::from(waiting_in(card, lane));
        load
    })
}

fn next(
    held: &Held,
    (cards, places): (&[Card], &[Place]),
    lane: &str,
    but: &str,
) -> Option<(String, Place)> {
    let mut all: Vec<&Card> = cards.iter().filter(|card| waiting_in(card, lane)).collect();
    all.retain(|card| card.id() != but);
    all.sort_by_key(|card| since(card));
    let ready = |card: &Card| {
        Some((
            card.id().to_string(),
            held.room(card, lane, (cards, places))?,
        ))
    };
    all.into_iter().find_map(ready)
}

fn answering(card: &Card) -> bool {
    pending(card, None).is_some() || pending_dialog(card.items())
}

fn wait(card: &mut Card, work: &Work, (lane, at, by): (&str, i64, &Person)) {
    if card.is("column", "backlog") {
        card.say("column", PLAN);
    }
    card.say("state", "idle");
    let mut held = work.value();
    set(&mut held, "name", string(lane));
    set(&mut held, "at", Value::Number(at as f64));
    set(&mut held, "by", author(by));
    card.set(FIELD, held);
}

fn placed_at(card: &mut Card, standing: Standing) {
    if let Some(held) = within(&mut card.0, FIELD) {
        set(held, "place", Value::Number(standing.place as f64));
        set(held, FULL, Value::Bool(standing.full));
        set(held, PAUSED, Value::Bool(standing.paused));
    }
}

fn stands(card: &Card) -> Standing {
    let held = waits(card);
    let on = |name| held.is_some_and(|held| holds(held.get(name)));
    Standing {
        place: held.and_then(|held| whole(held, "place")).unwrap_or(0),
        full: on(FULL),
        paused: on(PAUSED),
    }
}

fn ahead(cards: &[Card], id: &str) -> Option<i64> {
    let own = cards.iter().find(|card| card.id() == id)?;
    let lane = waits(own).map(|held| text(held, "name"))?;
    let line = cards.iter().filter(|card| waiting_in(card, lane));
    let first = line.filter_map(since).min()?;
    let behind = since(own).is_some_and(|at| at > first);
    waiting_in(own, lane).then_some(if behind { first - 1 } else { first })
}

impl Lanes {
    pub fn open(data: &Path) -> Lanes {
        let held = Held {
            limits: Limits::load(data),
            told: Value::Null,
            closed: false,
            paused: false,
            full: false,
        };
        Lanes {
            data: data.to_path_buf(),
            held: Mutex::new(held),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pause(&self, on: bool) -> bool {
        std::mem::replace(&mut self.held().paused, on)
    }

    pub(crate) fn building(&self) -> Option<usize> {
        self.held().limits.of(BUILD)
    }

    pub fn full(&self) -> bool {
        self.held().full
    }

    pub fn still<T>(&self, work: impl FnOnce() -> T) -> T {
        let _held = self.held();
        work()
    }

    pub fn close(&self) {
        self.held().closed = true;
    }
}

impl Held {
    fn opens(&self, lane: &str) -> bool {
        !self.closed && !self.full && !self.pausing(lane)
    }

    fn room(&self, card: &Card, lane: &str, (cards, places): (&[Card], &[Place])) -> Option<Place> {
        let load = load(cards, lane, card.id());
        let plans = lane == PLAN;
        let limit = self.limits.of(lane).filter(|_| plans);
        if !self.opens(lane) || limit.is_some_and(|limit| load.working >= limit) {
            return None;
        }
        picked(card, places, (&busy(cards, card.id()), !plans))
    }

    fn pausing(&self, lane: &str) -> bool {
        self.paused || self.limits.paused(lane)
    }
}

#[cfg(test)]
pub(crate) mod tests;
