use super::REVIEW;
use crate::card::Card;
use crate::crew::Place;
use crate::flow::Flow;
use crate::machine::now;
use crate::owing::{READING, marked, step};
use crate::value::{figure, whole};
use json::Value;

const SINCE: &str = "since";

fn since(card: &Card) -> Option<i64> {
    step(card, READING).and_then(|due| whole(&due, SINCE))
}

impl Flow {
    pub(crate) fn review_room<T>(
        &self,
        id: &str,
        begin: impl FnOnce(&mut Card, Option<&Place>) -> T,
    ) -> Option<T> {
        let places = self.places();
        let held = self.lanes.held();
        let cards = self.store.light();
        self.store.change(id, |card| {
            let place = held.room(card, REVIEW, (&cards, &places));
            begin(card, place.as_ref())
        })
    }

    pub(crate) fn review_waits(card: &mut Card) {
        let at = since(card).map_or_else(|| figure(now()), |at| Value::Number(at as f64));
        marked(card, READING, (SINCE, at));
    }

    pub(super) fn reviews_next(&self) {
        let places = self.places();
        let held = self.lanes.held();
        let first = self.store.look(|cards| {
            let waiting = cards.iter().filter(|card| since(card).is_some());
            let roomy = waiting.filter(|card| held.room(card, REVIEW, (cards, &places)).is_some());
            roomy
                .min_by_key(|card| since(card))
                .map(|card| card.id().to_string())
        });
        drop(held);
        if let Some(id) = first {
            self.store.changed((&id, false), |card| {
                marked(card, READING, (SINCE, Value::Null))
            });
            self.read_due(&id);
        }
    }
}
