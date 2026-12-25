use super::OPEN;
use super::signals::{Last, Seen};
use crate::assigning::USUAL;
use crate::board::Board;
use crate::card::Card;
use crate::speaking;
use crate::titles;
use crate::value::{set, string, text, whole};
use json::Value;
use words::translate_in;

pub const CARD: &str = "card";
const PROPOSED: &str = "proposed";
const WAITING: usize = 3;
const STANDS: u64 = 30 * 60 * 1000;
const FRESH: u64 = 2 * 60 * 60 * 1000;

fn stands(found: &Value, now: u64) -> bool {
    let first = whole(found, "first").unwrap_or(0).unsigned_abs();
    let old = now.saturating_sub(first) >= STANDS;
    text(found, "state") == OPEN && old && found.get(CARD).is_none()
}

pub fn due<'a>(found: &[Value], seen: &'a [Seen], now: u64) -> Option<(&'a Seen, &'a Last)> {
    let ready = |one: &Seen| {
        let mut own = found.iter().filter(|each| text(each, "key") == one.key());
        own.any(|each| stands(each, now))
    };
    let failing = seen
        .iter()
        .filter_map(|one| Some((one, one.last.as_ref()?)));
    let mut failing = failing.filter(|(_, last)| now.saturating_sub(last.at) < FRESH);
    failing.find(|(one, _)| ready(one))
}

fn about(card: &Card, subject: &str) -> bool {
    let says = |name: &str| card.text(name).contains(subject);
    !card.is("column", "done") && (says("title") || says("description"))
}

fn full(cards: &[Card]) -> bool {
    let waits = |card: &&Card| card.is("column", "backlog") && !card.text(PROPOSED).is_empty();
    cards.iter().filter(waits).count() >= WAITING
}

impl Board {
    fn proposed(&self, seen: &Seen, last: &Last) -> Option<String> {
        let from = self.flow.store.get(&last.card)?;
        let spoken = from.text(speaking::FIELD).to_string();
        let said = |words: String| string(translate_in(&spoken, &words));
        let mut fields = vec![
            ("title", said(format!("Fix the test {}", seen.subject))),
            (
                "description",
                said(format!(
                    "The test {} failed in more than one task. First check whether the main branch already has it fixed; if so, say so and stop. Otherwise prove the cause, write what fails before the fix, and change only that.",
                    seen.subject
                )),
            ),
            (titles::BY, string(titles::MODEL)),
            ("project", string(from.text("project"))),
            ("model", string(from.text("model"))),
            (PROPOSED, string(seen.key())),
            ("priority", string(USUAL)),
        ];
        if !spoken.is_empty() {
            fields.push((speaking::FIELD, string(&spoken)));
        }
        let id = self.flow.random.uuid();
        self.flow.store.add(Card::blank(&id, fields), true);
        self.flow
            .did(&id, "task propose", &[("finding", &seen.key())]);
        Some(id)
    }

    pub(super) fn proposes(&self, seen: &[Seen], now: u64) {
        let own = &self.supervising;
        let Some((one, last)) = due(&own.found(), seen, now) else {
            return;
        };
        let (known, full) = self.flow.store.look(|cards| {
            let known = cards.iter().find(|card| about(card, &one.subject));
            (known.map(|card| card.id().to_string()), full(cards))
        });
        let id = match known {
            Some(id) => Some(id),
            None if full => None,
            None => self.proposed(one, last),
        };
        let mut found = own.found();
        let kept = found.iter_mut().find(|each| text(each, "key") == one.key());
        if let Some((kept, id)) = kept.zip(id) {
            set(kept, CARD, string(id));
        }
    }
}

#[cfg(test)]
mod tests;
