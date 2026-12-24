use super::{ALONE, OFF, PULL, TRIED, noted, stale, waiting, wanted};
use crate::begins::Work;
use crate::card::Card;
use crate::fixing::{lapsed, waits_alone};
use crate::flow::Flow;
use crate::rework::unwaited;
use crate::starting::begun;
use crate::trouble::since;
use crate::value::{list, set, string, text};
use json::Value;

const SEEN: &str = "seen";
const SILENT: &str = "The fix did not begin: GitHub did not answer";
const LAPSED: &str = "The fix left the queue: the squad turned it off, or the pull request or its branch changed meanwhile";

fn noted_for(item: &Value, what: &str) -> bool {
    text(item, "kind") == "note" && text(item, ALONE) == what
}

fn untried(card: &mut Card, what: &str) {
    card.items_with(|items| {
        let mut items = items.iter_mut().rev();
        if let Some(note) = items.find(|item| noted_for(item, what)) {
            set(note, TRIED, Value::Array(Vec::new()));
        }
    });
}

fn same(card: &Card, what: &str) -> bool {
    let mut items = card.items().iter().rev();
    let Some(note) = items.find(|item| noted_for(item, what)) else {
        return false;
    };
    let held = |name: &str, each: &str| {
        let mut all = list(note, name).iter();
        all.any(|known| known.as_str() == Some(each))
    };
    since(card, what).iter().all(|(pull, _)| held(TRIED, pull))
        && waiting(card).iter().all(|pull| held(SEEN, pull))
}

pub(super) fn begins(card: &mut Card, (words, what): (&str, &str)) {
    let pulls = since(card, what).into_iter().map(|(pull, _)| pull);
    let pulls: Vec<String> = pulls.collect();
    let mut note = noted((PULL, words), what, &pulls);
    let seen = waiting(card)
        .iter()
        .map(String::as_str)
        .map(string)
        .collect();
    set(&mut note, SEEN, Value::Array(seen));
    card.push(note);
}

impl Flow {
    pub(crate) fn lapses(&self, card: &mut Card, work: &Work) -> bool {
        let Some(what) = waits_alone(card, work) else {
            return false;
        };
        if self.still_mends(card, what) {
            return false;
        }
        self.leaves(card, work, (what, LAPSED));
        true
    }

    fn still_mends(&self, card: &Card, what: &str) -> bool {
        self.autonomy(card) != OFF && wanted(card, what) && same(card, what)
    }

    fn leaves(&self, card: &mut Card, work: &Work, (what, why): (&str, &str)) {
        lapsed(card, work);
        untried(card, what);
        card.push(noted((PULL, why), "", &[]));
        self.delivery.following.soon(card.id());
    }

    pub(crate) fn lapses_late(&self, id: &str, work: &Work) -> bool {
        let card = self.store.get(id);
        let Some(card) = card.filter(|card| waits_alone(card, work).is_some()) else {
            return false;
        };
        let read = self.delivery.looked(self, &card);
        let now = self.store.get(id);
        let moved = now.is_none_or(|card| stale(&self.programs, &card));
        let left = self.store.change(id, |card| {
            let Some(what) = waits_alone(card, work) else {
                return true;
            };
            if read && !moved && self.still_mends(card, what) {
                return false;
            }
            let why = if read { LAPSED } else { SILENT };
            self.leaves(card, work, (what, why));
            begun(card);
            unwaited(card);
            true
        });
        let left = left.unwrap_or(true);
        if left {
            self.admits();
        }
        left
    }
}
