use crate::card::{Card, item_id};
use crate::concluding::{concluded, read, reviews};
use crate::flow::Flow;
use crate::following::followed;
use crate::opinion::again::{answers, lapsed, named, tried};
use crate::opinion::findings::raise_open;
use crate::opinion::mending;
use crate::opinion::{KEY, Reading, begun, former_alone, is_reading, print, shown, state};
use crate::owing::{READING, step};
use crate::people::Person;
use crate::reviewing::{PRINT, SEEN, tell, told};
use crate::tasks;
use crate::threads::Changed;
use crate::trouble::open;
use crate::value::{list, text, whole};
use json::Value;

#[cfg(test)]
mod tests;

pub(super) fn ready(card: &Card) -> bool {
    let trees = tasks::trees_of(card);
    let mut pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    card.is("state", "idle") && card.is("column", "review") && (reviews(card) || pulls.any(open))
}

fn known(card: &Card, now: &str) -> bool {
    let opinion = card.0.get(KEY);
    told(card, SEEN) == now || opinion.is_some_and(|held| text(held, PRINT) == now)
}

pub fn cleared(card: &Card) -> bool {
    let Some(held) = card.0.get(KEY).filter(|_| state(card) == "done") else {
        return false;
    };
    let settled = |each: &Value| text(each, "state") == "ignored";
    text(held, "print") == told(card, PRINT)
        && whole(held, "left").unwrap_or(0) == 0
        && list(held, "skipped").is_empty()
        && list(held, "findings").iter().all(settled)
}

pub fn mends(
    card: &mut Card,
    (reading, hands): (&Reading, bool),
    lines: &[Changed],
) -> Vec<String> {
    if !hands || !ready(card) || mending::stops(card) {
        return Vec::new();
    }
    let wanted = mending::wanted(card);
    let server = Person::server();
    let raised = raise_open(card, &reading.diff, (lines, wanted), &server).unwrap_or_default();
    if !raised.is_empty() {
        mending::sent(card, &server);
    }
    raised
}

pub fn stopped(card: &mut Card) {
    let held = card.0.get(KEY);
    let former = held.and_then(|held| held.get("former")).cloned();
    card.set(KEY, former.unwrap_or(Value::Null));
}

fn marks(card: &mut Card, owed: &Value, now: &str) -> Option<Option<String>> {
    let same = text(owed, PRINT) == now && told(card, PRINT) == now;
    if tried(owed) > 0 && !(same && answers(card, owed)) {
        lapsed(card, owed);
        return None;
    }
    tell(card, PRINT, now);
    Some(concluded(card))
}

fn starts(card: &mut Card, reading: &Reading, owed: &Value) -> Result<Value, bool> {
    let again = reading.tries > 0;
    let moved = told(card, PRINT) != text(owed, PRINT);
    let over = match again {
        true => moved || !answers(card, owed) || read(card),
        false => known(card, &print(&reading.diff)),
    };
    if over {
        return Err(true);
    }
    if !ready(card) || begun(card, reading).is_err() {
        return Err(false);
    }
    Ok(former_alone(card).unwrap_or(Value::Null))
}

impl Flow {
    pub(crate) fn read_due(&self, id: &str) {
        let due = self.card(id).ok().filter(ready);
        let Some(due) = due.and_then(|card| step(&card, READING)) else {
            return self.concludes(id);
        };
        let which = text(&due, "id").to_string();
        self.background(id, move |flow, id| {
            if flow.read_alone(id, &due)? {
                flow.repaid(id, (READING, &which));
                if let Ok(card) = flow.card(id)
                    && followed(&card)
                {
                    flow.looks_on(&card);
                }
            }
            Ok(())
        });
    }

    fn outdated(&self, id: &str, opinion: &str) {
        let own = self.store.edit(id, |card| {
            let own = is_reading(card, opinion);
            if own {
                stopped(card);
            }
            own
        });
        let pid = self.readers.reading(id, opinion);
        if let Some(pid) = pid.filter(|_| own == Some(true)) {
            self.runner.signal(pid);
        }
    }

    fn begins_alone(&self, id: &str, reading: &mut Reading, owed: &Value) -> Result<Value, bool> {
        loop {
            self.readers.waits(id);
            let begun = self.review_room(id, |card, place| {
                if self.readers.asked(id) {
                    return None;
                }
                let Some(model) = self.reviewer(card) else {
                    return Some(Err(true));
                };
                let Some(place) = place else {
                    Flow::review_waits(card);
                    return Some(Err(false));
                };
                reading.model = model;
                let begun = starts(card, reading, owed);
                if begun.is_ok() {
                    self.stationed(card, place, None);
                }
                Some(begun)
            });
            if let Some(begun) = begun.unwrap_or(Some(Err(false))) {
                return begun;
            }
        }
    }

    fn read_alone(&self, id: &str, owed: &Value) -> Result<bool, String> {
        let card = self.card(id)?;
        let older = named(&card).to_string();
        let diff = tasks::changes(&self.programs, &card);
        let now = print(&diff);
        let tries = tried(owed);
        let marked = self
            .store
            .changed((id, false), |card| marks(card, owed, &now));
        let Some(claim) = marked.flatten() else {
            self.concludes(id);
            return Ok(true);
        };
        if claim.is_some() {
            self.opening(id, claim);
            return Ok(true);
        }
        let card = self.card(id)?;
        let parts = shown::parts(&diff);
        if parts.is_empty() || (tries == 0 && known(&card, &now)) {
            return Ok(true);
        }
        let Some(model) = self.reviewer(&card) else {
            return Ok(true);
        };
        self.outdated(id, &older);
        let mut reading = Reading {
            id: item_id(),
            model,
            by: Person::server(),
            alone: true,
            tries,
            diff,
            parts,
        };
        let before = match self.begins_alone(id, &mut reading, owed) {
            Ok(before) => before,
            Err(over) => return Ok(over),
        };
        self.opined(id, &reading);
        let closing = self.readers.closing();
        self.store.changed((id, false), |card| {
            let own = named(card) == reading.id;
            match closing {
                true if own => card.set(KEY, before),
                true => {}
                false => tell(card, SEEN, &now),
            }
        });
        Ok(!closing)
    }
}
