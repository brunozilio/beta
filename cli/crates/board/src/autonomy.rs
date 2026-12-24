use crate::acts::{FIX, MERGE};
use crate::card::{Card, item};
use crate::due::claimed;
use crate::fixing::{self, trouble};
use crate::flow::Flow;
use crate::git;
use crate::guarding::busy;
use crate::lanes;
use crate::machine::Programs;
use crate::merging::{Open, merge, opened};
use crate::opinion::{cleared, print, reads};
use crate::owing::{READING, owe, step};
use crate::queue::{HELD, QUEUED};
use crate::resuming::asking;
use crate::reviewing::{FAILED, PRINT, told};
use crate::risk;
use crate::routes::Refused;
use crate::syncing;
use crate::tasks::{self, path_of, trees_of};
use crate::threads::unsettled;
use crate::trouble::{CONFLICT, open, since};
use crate::value::{holds, list, object, string, text, whole};
use json::Value;
use std::sync::{Mutex, PoisonError};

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

fn tried(card: &Card, heads: &str) -> bool {
    let items = card.items().iter().rev();
    let mut since = items.take_while(|item| !person(item));
    since.any(|item| own(item, MERGES) && text(item, HEADS) == heads)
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

pub fn passes(pull: &Value) -> bool {
    let total = whole(pull, "checksTotal").unwrap_or(0);
    open(pull)
        && total > 0
        && text(pull, "checks") == "passing"
        && whole(pull, "checksPassed") == Some(total)
        && whole(pull, "checksRan").unwrap_or(0) > 0
        && text(pull, "mergeable") == "MERGEABLE"
        && READY.contains(&text(pull, "mergeState"))
        && pull.get("refused") == Some(&Value::Bool(false))
}

fn fits(card: &Card) -> bool {
    let trees = trees_of(card);
    let mut pulls = trees
        .iter()
        .filter_map(|tree| tree.get("pull"))
        .filter(|pull| **pull != Value::Null)
        .peekable();
    let settled = |pull: &Value| passes(pull) || text(pull, "state") == "MERGED";
    quiet(card)
        && cleared(card)
        && risk::frees(card)
        && !unsettled(card)
        && told(card, FAILED).is_empty()
        && step(card, READING).is_none()
        && pulls.peek().is_some()
        && pulls.all(settled)
        && trees.iter().filter_map(|tree| tree.get("pull")).any(passes)
}

pub fn merges(card: &Card) -> bool {
    rests(card) && fits(card) && !tried(card, &heads(card))
}

enum Landed {
    Done(&'static str),
    Moved,
    Waits,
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
            if !rests(card) || next > TRIES {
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

    fn merges_alone(&self, id: &str) {
        let claim = self.store.change(id, |card| match merges(card) {
            true => claimed(card).zip(Some(heads(card))),
            false => None,
        });
        let Some((which, heads)) = claim.flatten() else {
            return;
        };
        self.background(id, move |flow, id| {
            let landed = flow.lands(id);
            flow.tells_merge(id, &landed, &heads);
            flow.paid(id, &which);
            match landed {
                Ok(Landed::Done(_)) => flow.landed(id),
                Ok(Landed::Moved) => flow.read_due(id),
                Ok(Landed::Waits) | Err(_) => {}
            }
            Ok(())
        });
    }

    fn tells_merge(&self, id: &str, landed: &Result<Landed, Refused>, heads: &str) {
        let line = self.store.get(id).map(|card| risk::told(&card).to_string());
        let line = line.unwrap_or_default();
        let (look, words) = match landed {
            Ok(Landed::Done(method)) => {
                self.did(id, MERGE, &[("method", method), ("risk", &line)]);
                let words = format!("Merged without a review, the risk is low: {line}");
                (PULL, words)
            }
            Err(Refused(_, why)) => {
                let words = format!("The merge waits for you, it failed on its own: {why}");
                (FAIL, words)
            }
            Ok(Landed::Moved) => {
                let reading = |card: &mut Card| owe(card, READING, object(Vec::new()));
                self.store.changed((id, false), reading);
                return;
            }
            Ok(Landed::Waits) => return,
        };
        let note = noted((look, &words), MERGES, heads);
        self.store.change(id, |card| card.push(note));
    }

    fn lands(&self, id: &str) -> Result<Landed, Refused> {
        let card = self.card(id)?;
        if print(&tasks::changes(&self.programs, &card)) != told(&card, PRINT) {
            return Ok(Landed::Moved);
        }
        let programs = self.programs_for(&card)?;
        let Ok(open) = opened(&programs, &card) else {
            return Ok(Landed::Waits);
        };
        let open: Option<Vec<Open>> = open.into_iter().map(Open::pinned).collect();
        let ready = open.filter(|open| {
            open.iter().all(|each| passes(each.seen())) && pushed(&programs, &card, open)
        });
        let Some(open) = ready else {
            return Ok(Landed::Waits);
        };
        let methods = open.iter().map(|each| each.method(&programs));
        let Some(methods) = methods.collect::<Option<Vec<_>>>() else {
            return Ok(Landed::Waits);
        };
        let mut method = MERGES;
        for (each, own) in open.iter().zip(methods) {
            method = own;
            let fine = |seen: Option<&Value>| seen.is_some_and(passes) && each.unopposed(&programs);
            let still = |seen: Option<&Value>| Ok(fine(seen) && self.allows(id));
            if !still(each.look(&programs).as_ref())? || !merge(&programs, (each, method), still)? {
                return Ok(Landed::Waits);
            }
        }
        Ok(Landed::Done(method))
    }

    fn allows(&self, id: &str) -> bool {
        let now = self.store.get(id);
        now.is_some_and(|now| fits(&now) && self.autonomy(&now) == MERGES)
    }
}

fn stale(programs: &Programs, card: &Card) -> bool {
    trees_of(card).iter().any(|tree| {
        let pull = tree.get("pull").filter(|pull| open(pull));
        let head = pull.map_or("", |pull| text(pull, "head"));
        !head.is_empty() && syncing::head(programs, &path_of(tree)) != head
    })
}

fn pushed(programs: &Programs, card: &Card, all: &[Open]) -> bool {
    let trees = trees_of(card);
    let mut waiting = trees
        .iter()
        .filter_map(|tree| Some((tree, tree.get("pull").filter(|pull| open(pull))?)));
    waiting.all(|(tree, pull)| {
        let path = path_of(tree);
        let same = |each: &&Open| text(each.seen(), "url") == text(pull, "url");
        let head = all
            .iter()
            .find(same)
            .map_or("", |each| text(each.seen(), "head"));
        !git::dirty(programs, &path) && syncing::head(programs, &path) == head
    })
}

#[cfg(test)]
mod tests;
