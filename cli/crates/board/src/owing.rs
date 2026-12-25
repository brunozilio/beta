use crate::card::{Card, item_id};
use crate::flow::Flow;
use crate::guarding::busy;
use crate::issuing::ISSUE;
use crate::tasks::{self, trees_of};
use crate::value::{object, set, string, text, within};
use json::Value;

const OWING: &str = "owing";
pub const TITLE: &str = "title";
pub const UNDERSTOOD: &str = "understood";
pub const READING: &str = "reading";
pub const FOLDER: &str = "folder";

pub fn owe(card: &mut Card, name: &str, mut step: Value) {
    set(&mut step, "id", string(item_id()));
    if within(&mut card.0, OWING).is_none_or(|owing| *owing == Value::Null) {
        card.set(OWING, object(Vec::new()));
    }
    if let Some(owing) = within(&mut card.0, OWING) {
        set(owing, name, step);
    }
}

pub fn step(card: &Card, name: &str) -> Option<Value> {
    let found = card.0.get(OWING).and_then(|owing| owing.get(name));
    found.filter(|step| **step != Value::Null).cloned()
}

pub fn marked(card: &mut Card, name: &str, (field, value): (&str, Value)) {
    let step = within(&mut card.0, OWING).and_then(|owing| within(owing, name));
    if let Some(step) = step.filter(|step| **step != Value::Null) {
        set(step, field, value);
    }
}

pub fn ranked(card: &mut Card) {
    if step(card, TITLE).is_none() {
        card.usual();
    }
}

pub fn owing(card: &Card) -> bool {
    [TITLE, UNDERSTOOD, ISSUE, FOLDER, READING]
        .iter()
        .any(|name| step(card, name).is_some())
}

pub(crate) fn shipped(card: &Card) -> bool {
    let trees = trees_of(card);
    let mut pulls = trees
        .iter()
        .filter_map(|tree| tree.get("pull"))
        .filter(|pull| **pull != Value::Null)
        .peekable();
    let any = pulls.peek().is_some();
    any && card.is("column", "done")
        && busy(card).is_none()
        && pulls.all(|pull| text(pull, "state") == "MERGED")
}

impl Flow {
    pub(crate) fn owes(&self, id: &str, name: &str) -> String {
        let made = self.store.changed((id, false), |card| {
            owe(card, name, object(Vec::new()));
            step(card, name)
        });
        made.flatten()
            .map_or(String::new(), |step| text(&step, "id").to_string())
    }

    pub(crate) fn repaid(&self, id: &str, (name, which): (&str, &str)) {
        self.store.changed((id, false), |card| {
            let same = step(card, name).is_some_and(|step| text(&step, "id") == which);
            if let Some(owing) = within(&mut card.0, OWING).filter(|_| same) {
                set(owing, name, Value::Null);
            }
            if same && name == TITLE {
                card.usual();
            }
        });
    }

    pub(crate) fn cleared(&self, id: &str) {
        let Ok(card) = self.card(id) else {
            return;
        };
        let Some(due) = step(&card, FOLDER) else {
            return;
        };
        if shipped(&card) {
            tasks::drop_kept(&self.programs, &card);
        }
        self.repaid(id, (FOLDER, text(&due, "id")));
    }

    pub(crate) fn caught_up(&self, id: &str) {
        self.issue_moved(id, true);
        self.cleared(id);
        self.read_due(id);
        let Ok(card) = self.card(id) else {
            return;
        };
        if let Some(due) = step(&card, TITLE) {
            self.retitled(id);
            self.repaid(id, (TITLE, text(&due, "id")));
        }
    }
}

#[cfg(test)]
mod tests;
