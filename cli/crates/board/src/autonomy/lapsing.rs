use super::{ALONE, OFF, PULL, TRIED, noted, stale, waiting, wanted};
use crate::acts::FIX;
use crate::begins::Work;
use crate::card::Card;
use crate::fixing::{attempt, begins as begins_now, has_begun, lapsed, waits_alone};
use crate::flow::Flow;
use crate::lanes::waits;
use crate::queue::HELD;
use crate::rework::unwaited;
use crate::risk;
use crate::starting::{begun, starting};
use crate::trouble::since;
use crate::value::{holds, list, set, string, text};
use json::Value;

const SEEN: &str = "seen";
const SILENT: &str = "The fix did not begin: GitHub did not answer";
const STOPPED: &str = "The fix did not begin: a person stopped it";
const WRITTEN: &str = "The fix did not begin: a person wrote first";
const RESTARTED: &str = "The fix did not begin: the server restarted";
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

fn tried_by(card: &Card, held: &Value) -> Work {
    Work {
        fix: attempt(card, text(held, "text")).to_string(),
        ..Work::read(held)
    }
}

fn given_back(card: &mut Card, work: &Work, (what, why): (&str, &str)) {
    lapsed(card, work);
    untried(card, what);
    card.push(noted((PULL, why), "", &[]));
}

pub fn cut(card: &mut Card) -> bool {
    let work = starting(card).map(|held| tried_by(card, held));
    let what = work.as_ref().and_then(|work| waits_alone(card, work));
    let (Some(work), Some(what)) = (work, what) else {
        return false;
    };
    given_back(card, &work, (what, RESTARTED));
    begun(card);
    unwaited(card);
    true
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

    fn leaves(&self, card: &mut Card, work: &Work, told: (&str, &str)) {
        given_back(card, work, told);
        self.delivery.following.soon(card.id());
    }

    pub(crate) fn gives_way(&self, card: &mut Card) -> bool {
        self.canceled(card, WRITTEN)
    }

    pub(crate) fn stops_fix(&self, card: &mut Card) -> bool {
        let stopped = self.canceled(card, STOPPED);
        if stopped {
            card.set(HELD, Value::Bool(true));
        }
        stopped
    }

    fn canceled(&self, card: &mut Card, why: &str) -> bool {
        let work = waits(card).or_else(|| starting(card));
        let work = work.map(|held| tried_by(card, held));
        let Some(work) = work.filter(|_| !has_begun(card)) else {
            return false;
        };
        let Some(what) = waits_alone(card, &work) else {
            return false;
        };
        self.leaves(card, &work, (what, why));
        begun(card);
        true
    }

    pub(crate) fn fix_begun(&self, id: &str, work: &Work) -> Option<(&'static str, String)> {
        let card = self.store.get(id)?;
        waits_alone(&card, work).map(|what| (what, risk::told(&card).to_string()))
    }

    pub(crate) fn tells_fix(&self, id: &str, (what, line): (&str, &str)) {
        let fields = [("what", what), ("risk", line)];
        let known = if line.is_empty() { 1 } else { 2 };
        self.did(id, FIX, &fields[..known]);
    }

    pub(crate) fn lapses_late(&self, id: &str, work: &Work) -> bool {
        if work.fix.is_empty() {
            return false;
        }
        let card = self.store.get(id);
        let Some(card) = card.filter(|card| waits_alone(card, work).is_some()) else {
            return true;
        };
        let read = self.delivery.looked(self, &card);
        let now = self.store.get(id);
        let moved = now.is_none_or(|card| stale(&self.programs, &card));
        let left = self.store.change(id, |card| {
            let Some(what) = waits_alone(card, work) else {
                return true;
            };
            let stopped = holds(card.0.get(HELD));
            if !stopped && read && !moved && self.still_mends(card, what) {
                begins_now(card);
                return false;
            }
            let why = match (stopped, read) {
                (true, _) => STOPPED,
                (_, true) => LAPSED,
                (_, false) => SILENT,
            };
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
