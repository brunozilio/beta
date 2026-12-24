use crate::card::{Card, item_id};
use crate::concluding::{concluded, reviews};
use crate::flow::Flow;
use crate::following::followed;
use crate::opinion::findings::raise_open;
use crate::opinion::mending;
use crate::opinion::{KEY, Reading, begun, print, shown, state};
use crate::owing::{READING, step};
use crate::people::Person;
use crate::reviewing::{PRINT, SEEN, tell, told};
use crate::tasks;
use crate::threads::Changed;
use crate::trouble::open;
use crate::value::{list, text, whole};
use json::Value;

fn ready(card: &Card) -> bool {
    let trees = tasks::trees_of(card);
    let mut pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    card.is("state", "idle") && card.is("column", "review") && (reviews(card) || pulls.any(open))
}

fn known(card: &Card, now: &str) -> bool {
    let opinion = card.0.get(KEY).map_or("", |held| text(held, PRINT));
    told(card, SEEN) == now || opinion == now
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
    if !hands || !ready(card) || mending::spent(card) {
        return Vec::new();
    }
    let server = Person::server();
    let raised = raise_open(card, &reading.diff, lines, &server).unwrap_or_default();
    if !raised.is_empty() {
        mending::sent(card, &server);
    }
    raised
}

fn former(card: &Card) -> Value {
    let held = card.0.get(KEY).filter(|held| text(held, "state") == "done");
    held.cloned().unwrap_or(Value::Null)
}

impl Flow {
    pub(crate) fn read_due(&self, id: &str) {
        let due = self.card(id).ok().filter(ready);
        let Some(due) = due.and_then(|card| step(&card, READING)) else {
            return self.concludes(id);
        };
        let which = text(&due, "id").to_string();
        self.background(id, move |flow, id| {
            if flow.read_alone(id)? {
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

    fn read_alone(&self, id: &str) -> Result<bool, String> {
        let card = self.card(id)?;
        let diff = tasks::changes(&self.programs, &card);
        let now = print(&diff);
        let claim = self.store.changed((id, false), |card| {
            tell(card, PRINT, &now);
            concluded(card)
        });
        if let Some(claim) = claim.flatten() {
            self.opening(id, Some(claim));
            return Ok(true);
        }
        let parts = shown::parts(&diff);
        if parts.is_empty() || known(&card, &now) {
            return Ok(true);
        }
        let Some(model) = self.reviewer(&card) else {
            return Ok(true);
        };
        if state(&card) == "running" {
            self.unread(id);
        }
        let reading = Reading {
            id: item_id(),
            model,
            by: Person::server(),
            alone: true,
            diff,
            parts,
        };
        let begun = self.store.change(id, |card| {
            let before = former(card);
            let begun = ready(card) && begun(card, &reading).is_ok();
            begun.then_some(before)
        });
        let Some(before) = begun.flatten() else {
            return Ok(false);
        };
        self.opined(id, &reading);
        let closing = self.readers.closing();
        self.store.changed((id, false), |card| {
            let own = card.0.get(KEY).map_or("", |held| text(held, "id")) == reading.id;
            match closing {
                true if own => card.set(KEY, before),
                true => {}
                false => tell(card, SEEN, &now),
            }
        });
        Ok(!closing)
    }
}
