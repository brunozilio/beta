use crate::card::Card;
use crate::concluding::read;
use crate::flow::Flow;
use crate::machine::now;
use crate::opinion::alone::ready;
use crate::opinion::{KEY, Reading, state};
use crate::owing::{READING, owe, step};
use crate::reviewing::{FAILED, PRINT, SEEN, tell};
use crate::value::{cut, figure, object, set, string, text, whole, within};
use json::Value;

const ERROR: usize = 400;
const AGAIN: &str = "again";
const AT: &str = "at";
const TRIES: &str = "tries";
const MINUTE: u64 = 60_000;
const WAITS: [u64; 3] = [2 * MINUTE, 5 * MINUTE, 10 * MINUTE];
const UNSTARTED: u64 = 10 * MINUTE;

pub struct Missed {
    pub why: String,
    pub passing: bool,
}

impl From<String> for Missed {
    fn from(why: String) -> Self {
        let passing = false;
        Missed { why, passing }
    }
}

pub fn failed(card: &mut Card, why: &str) {
    let Some(held) = within(&mut card.0, KEY) else {
        return;
    };
    let kept = |name: &'static str| (name, held.get(name).cloned().unwrap_or(Value::Null));
    let mut fields = Vec::from(["id", "model", "by", "print", "review"].map(kept));
    fields.extend([
        ("state", string("failed")),
        ("at", figure(now())),
        ("error", string(cut(why, ERROR))),
    ]);
    *held = object(fields);
}

pub fn missed(card: &mut Card, reading: &Reading, missed: &Missed) {
    failed(card, &missed.why);
    let wait = WAITS.get(reading.tries);
    let Some(wait) = wait.filter(|_| reading.alone && missed.passing) else {
        return;
    };
    if let Some(held) = within(&mut card.0, KEY) {
        let again = vec![
            (AT, figure(now() + wait)),
            (TRIES, figure(reading.tries as u64 + 1)),
        ];
        set(held, AGAIN, object(again));
    }
}

pub fn tried(owed: &Value) -> usize {
    whole(owed, TRIES).map_or(0, |tries| usize::try_from(tries).unwrap_or(0))
}

pub fn named(card: &Card) -> &str {
    card.0.get(KEY).map_or("", |held| text(held, "id"))
}

pub fn answers(card: &Card, owed: &Value) -> bool {
    state(card) == "failed" && named(card) == text(owed, FAILED)
}

pub fn lapsed(card: &mut Card, owed: &Value) {
    if !answers(card, owed) {
        return;
    }
    if let Some(Value::Object(fields)) = within(&mut card.0, KEY) {
        fields.retain(|(name, _)| name != AGAIN);
    }
}

fn owed(card: &Card, now: u64) -> Option<Value> {
    if step(card, READING).is_some_and(|step| tried(&step) == 0) {
        return None;
    }
    let held = card.0.get(KEY).filter(|_| state(card) == "failed")?;
    let again = held.get(AGAIN)?;
    let at = whole(again, AT).and_then(|at| u64::try_from(at).ok())?;
    let owed = || {
        let tries = again.get(TRIES).cloned().unwrap_or(Value::Null);
        object(vec![
            (TRIES, tries),
            (PRINT, string(text(held, PRINT))),
            (FAILED, string(named(card))),
        ])
    };
    (at <= now && ready(card) && !read(card)).then(owed)
}

fn takes(card: &mut Card, now: u64) -> bool {
    let Some(owed) = owed(card, now) else {
        return false;
    };
    if let Some(again) = within(&mut card.0, KEY).and_then(|held| within(held, AGAIN)) {
        set(again, AT, figure(now + UNSTARTED));
    }
    tell(card, SEEN, "");
    owe(card, READING, owed);
    true
}

impl Flow {
    pub(crate) fn reads_again(&self) {
        let now = now();
        let due = |card: &&Card| owed(card, now).is_some() && self.reviewer(card).is_some();
        let found: Vec<String> = self.store.look(|cards| {
            let due = cards.iter().filter(due);
            due.map(|card| card.id().to_string()).collect()
        });
        for id in found {
            let taken = self.store.changed((&id, false), |card| takes(card, now));
            if taken == Some(true) {
                self.read_due(&id);
            }
        }
    }
}

#[cfg(test)]
mod tests;
