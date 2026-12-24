use crate::card::{Card, item_id};
use crate::concluding::{concluded, read, reviews};
use crate::flow::Flow;
use crate::opinion::again::{answers, failed, lapsed, named, tried};
use crate::opinion::findings::raise_open;
use crate::opinion::mending;
use crate::opinion::{HUGE, KEY, Reading, begun, former_alone, print, shown, state};
use crate::owing::{READING, step};
use crate::people::Person;
use crate::reviewing::{PRINT, SEEN, tell, told};
use crate::tasks;
use crate::threads::Changed;
use crate::trouble::open;
use crate::value::{list, text, whole};
use json::Value;

pub(super) fn ready(card: &Card) -> bool {
    let trees = tasks::trees_of(card);
    let mut pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    card.is("state", "idle") && card.is("column", "review") && (reviews(card) || pulls.any(open))
}

fn known(card: &Card, now: &str, again: bool) -> bool {
    let opinion = card.0.get(KEY).filter(|_| !again);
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

pub fn mends(card: &mut Card, reading: &Reading, lines: &[Changed]) -> Vec<String> {
    if !reading.alone || !ready(card) || mending::spent(card) {
        return Vec::new();
    }
    let server = Person::server();
    let raised = raise_open(card, &reading.diff, lines, &server).unwrap_or_default();
    if !raised.is_empty() {
        mending::sent(card, &server);
    }
    raised
}

fn marks(card: &mut Card, owed: &Value, (seen, now): (&str, &str)) -> Option<Option<String>> {
    let again = tried(owed) > 0;
    if again && (!answers(card, owed) || told(card, PRINT) != seen) {
        lapsed(card, owed);
        return None;
    }
    tell(card, PRINT, now);
    let claim = concluded(card);
    if again && claim.is_none() && text(owed, PRINT) != now {
        lapsed(card, owed);
        return None;
    }
    Some(claim)
}

fn starts(card: &mut Card, reading: &Reading, owed: &Value) -> Result<Value, bool> {
    if reading.tries > 0 && (!answers(card, owed) || read(card)) {
        return Err(true);
    }
    if !ready(card) || begun(card, reading).is_err() {
        return Err(false);
    }
    let before = former_alone(card).unwrap_or(Value::Null);
    if reading.text.is_empty() {
        failed(card, HUGE);
    }
    Ok(before)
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
            }
            Ok(())
        });
    }

    fn read_alone(&self, id: &str, owed: &Value) -> Result<bool, String> {
        let card = self.card(id)?;
        let diff = tasks::changes(&self.programs, &card);
        let now = print(&diff);
        let tries = tried(owed);
        let seen = told(&card, PRINT);
        let marked = self
            .store
            .changed((id, false), |card| marks(card, owed, (seen, &now)));
        let Some(claim) = marked.flatten() else {
            return Ok(true);
        };
        if claim.is_some() {
            self.opening(id, claim);
            return Ok(true);
        }
        if diff.is_empty() || known(&card, &now, tries > 0) {
            return Ok(true);
        }
        let Some(model) = self.reviewer(&card) else {
            return Ok(true);
        };
        if state(&card) == "running" {
            self.unread(id);
        }
        let shown = shown::shown(&diff);
        let mut reading = Reading {
            id: item_id(),
            model,
            by: Person::server(),
            alone: true,
            tries,
            diff,
            text: shown.text,
            skipped: shown.skipped,
        };
        let begun = self.store.change(id, |card| {
            reading.model = self.reviewer(card).ok_or(true)?;
            starts(card, &reading, owed)
        });
        let before = match begun.unwrap_or(Err(false)) {
            Ok(before) => before,
            Err(over) => return Ok(over),
        };
        if !reading.text.is_empty() {
            self.opined(id, &reading);
        }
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
