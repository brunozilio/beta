use crate::acts::FIX;
use crate::card::{Card, item};
use crate::fixing::{self, trouble};
use crate::flow::Flow;
use crate::guarding::busy;
use crate::lanes;
use crate::machine::Programs;
use crate::opinion::{cleared, reads};
use crate::owing::{READING, step};
use crate::queue::{HELD, QUEUED};
use crate::resuming::asking;
use crate::reviewing::{FAILED, told};
use crate::risk;
use crate::syncing;
use crate::tasks::{path_of, trees_of};
use crate::threads::unsettled;
use crate::trouble::{CONFLICT, open, since, target};
use crate::value::{holds, list, string, text, whole};
use json::Value;
use std::sync::{Mutex, PoisonError};

mod landing;

pub const FIELD: &str = "autonomy";
pub const MERGES: &str = "merge";
pub const FIXES: &str = "fix";
pub const OFF: &str = "off";
pub const LEVELS: [&str; 3] = [MERGES, FIXES, OFF];
pub const TRIES: usize = 2;
const AT_ONCE: usize = 2;
const ALONE: &str = "alone";
const PULL: &str = "pull";
const FAIL: &str = "fail";
const HEADS: &str = "heads";
const READY: [&str; 2] = ["CLEAN", "HAS_HOOKS"];

static STARTING: Mutex<()> = Mutex::new(());

pub fn level(given: &str) -> Option<&'static str> {
    match given {
        "" => Some(MERGES),
        given => LEVELS.into_iter().find(|level| *level == given),
    }
}

fn noted((look, words): (&str, &str), what: &str, heads: &str) -> Value {
    let fields = vec![
        ("text", string(words)),
        ("about", string(look)),
        (ALONE, string(what)),
        (HEADS, string(heads)),
    ];
    item("note", fields)
}

fn own(item: &Value, what: &str) -> bool {
    text(item, "kind") == "note" && text(item, ALONE) == what
}

fn person(item: &Value) -> bool {
    matches!(text(item, "kind"), "user" | "verdict")
}

fn tries(card: &Card, what: &str) -> usize {
    let items = card.items().iter().skip(since(card, what)).rev();
    let lately = items.take_while(|item| !person(item));
    lately.filter(|item| own(item, what)).count()
}

fn heads(card: &Card) -> String {
    let trees = trees_of(card);
    let pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    let heads: Vec<&str> = pulls.map(|pull| text(pull, "head")).collect();
    heads.join(" ")
}

fn tried(card: &Card) -> bool {
    let trees = trees_of(card);
    let pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    let waiting = pulls.filter(|pull| open(pull));
    let waiting: Vec<&str> = waiting.map(|pull| text(pull, "head")).collect();
    let items = card.items().iter().rev();
    let since = items.take_while(|item| !person(item));
    let mut heads = since
        .filter(|item| own(item, MERGES))
        .flat_map(|item| text(item, HEADS).split_whitespace());
    heads.any(|head| waiting.contains(&head))
}

fn quiet(card: &Card) -> bool {
    card.is("column", "review")
        && card.is("state", "idle")
        && !lanes::queued(card)
        && !holds(card.0.get(HELD))
        && list(&card.0, QUEUED).is_empty()
        && !asking(card)
        && !reads(card)
}

fn rests(card: &Card) -> bool {
    quiet(card) && busy(card).is_none()
}

pub fn passes(pull: &Value, base: &str) -> bool {
    let total = whole(pull, "checksTotal").unwrap_or(0);
    open(pull)
        && total > 0
        && text(pull, "checks") == "passing"
        && whole(pull, "checksPassed") == Some(total)
        && whole(pull, "checksRan").unwrap_or(0) > 0
        && text(pull, "mergeable") == "MERGEABLE"
        && READY.contains(&text(pull, "mergeState"))
        && pull.get("refused") == Some(&Value::Bool(false))
        && !base.is_empty()
        && text(pull, "base") == base
}

fn fits(card: &Card) -> bool {
    let trees = trees_of(card);
    let pull = |tree| Some((Value::get(tree, "pull")?, target(tree)));
    let pulls = trees.iter().filter_map(pull);
    let pulls: Vec<(&Value, &str)> = pulls.filter(|(pull, _)| **pull != Value::Null).collect();
    let ready = |(pull, base): &(&Value, &str)| passes(pull, base);
    let settled = |each: &(&Value, &str)| ready(each) || text(each.0, "state") == "MERGED";
    quiet(card)
        && cleared(card)
        && risk::frees(card)
        && !unsettled(card)
        && told(card, FAILED).is_empty()
        && step(card, READING).is_none()
        && pulls.iter().all(settled)
        && pulls.iter().any(ready)
}

pub fn merges(card: &Card) -> bool {
    rests(card) && fits(card) && !tried(card)
}

impl Flow {
    fn autonomy(&self, card: &Card) -> &'static str {
        let project = self.projects.of(card);
        project.map_or(OFF, |project| level(project.text(FIELD)).unwrap_or(OFF))
    }

    pub(crate) fn hands_findings(&self, id: &str) -> bool {
        let project = self.store.get(id).and_then(|card| self.projects.of(&card));
        project.is_none_or(|project| project.text(FIELD) != OFF)
    }

    pub(crate) fn presses_on(&self, id: &str) {
        let Ok(card) = self.card(id) else {
            return;
        };
        let level = self.autonomy(&card);
        if level == OFF || !rests(&card) {
            return;
        }
        match trouble(&card) {
            Some(what) if !stale(&self.programs, &card) => self.mends_pull(id, what),
            Some(_) => {}
            None if level == MERGES && merges(&card) => self.merges_alone(id),
            None => {}
        }
    }

    fn mends_pull(&self, id: &str, what: &'static str) {
        let _one = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
        let under_way = |cards: &[Card]| cards.iter().filter(|card| fixing::alone(card)).count();
        if self.store.look(under_way) >= AT_ONCE {
            return;
        }
        let begun = self.fixes_alone(id, what, |card| {
            let next = tries(card, what) + 1;
            if self.autonomy(card) == OFF || !rests(card) || next > TRIES {
                return false;
            }
            let words = match what {
                CONFLICT => format!("Resolving the conflict on its own, try {next} of {TRIES}"),
                _ => format!("Fixing the failing checks on its own, try {next} of {TRIES}"),
            };
            let heads = heads(card);
            card.push(noted((PULL, &words), what, &heads));
            true
        });
        if begun {
            self.did(id, FIX, &[("what", what)]);
        }
    }
}

fn stale(programs: &Programs, card: &Card) -> bool {
    trees_of(card).iter().any(|tree| {
        let pull = tree.get("pull").filter(|pull| open(pull));
        let head = pull.map_or("", |pull| text(pull, "head"));
        !head.is_empty() && syncing::head(programs, &path_of(tree)) != head
    })
}

#[cfg(test)]
mod tests;
