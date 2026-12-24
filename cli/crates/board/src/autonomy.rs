use crate::acts::FIX;
use crate::begins::Work;
use crate::card::{Card, item};
use crate::fixing::{self, trouble};
use crate::flow::Flow;
use crate::guarding::busy;
use crate::lanes;
use crate::machine::Programs;
use crate::opinion::{cleared, reads};
use crate::owing::{READING, step};
use crate::projects::Project;
use crate::queue::{HELD, QUEUED};
use crate::resuming::asking;
use crate::reviewing::{FAILED, told};
use crate::risk;
use crate::syncing;
use crate::tasks::{home_of, path_of, trees_of};
use crate::threads::unsettled;
use crate::trouble::{CONFLICT, open, since, target};
use crate::value::{holds, list, said, set, string, text, whole};
use json::Value;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

mod landing;
mod telling;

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
const TRIED: &str = "tried";
const READY: [&str; 2] = ["CLEAN", "HAS_HOOKS"];
const LAPSED: &str =
    "The fix left the queue: the squad turned it off or the pull request no longer needs it";

static STARTING: Mutex<()> = Mutex::new(());

pub fn level(given: &str) -> Option<&'static str> {
    match given {
        "" => Some(MERGES),
        given => known(given),
    }
}

fn known(given: &str) -> Option<&'static str> {
    LEVELS.into_iter().find(|level| *level == given)
}

pub fn chosen(asked: Option<&Value>, before: Option<&Project>) -> Result<Value, String> {
    let level = match asked.filter(|asked| **asked != Value::Null) {
        Some(asked) => known(asked.as_str().unwrap_or("")),
        None => level(before.map_or("", |before| before.text(FIELD))),
    };
    let why = "pick what goes on without a person: merge, fix or off";
    level.map(string).ok_or_else(|| why.to_string())
}

fn noted((look, words): (&str, &str), what: &str, tried: &[String]) -> Value {
    let tried = tried.iter().map(String::as_str).map(string).collect();
    let fields = vec![
        ("text", string(words)),
        ("about", string(look)),
        (ALONE, string(what)),
        (TRIED, Value::Array(tried)),
    ];
    item("note", fields)
}

fn own(item: &Value, what: &str, pull: &str) -> bool {
    let mut tried = list(item, TRIED).iter();
    text(item, "kind") == "note"
        && text(item, ALONE) == what
        && tried.any(|each| each.as_str() == Some(pull))
}

fn person(item: &Value) -> bool {
    matches!(text(item, "kind"), "user" | "verdict")
}

fn tries(card: &Card, what: &str) -> usize {
    let spent = |(pull, start): &(String, usize)| {
        let items = card.items().iter().skip(*start).rev();
        let lately = items.take_while(|item| !person(item));
        lately.filter(|item| own(item, what, pull)).count()
    };
    since(card, what).iter().map(spent).max().unwrap_or(0)
}

fn named((home, number): (&Path, &str), pull: &Value) -> String {
    format!("{} #{number} {}", home.display(), text(pull, "head"))
}

fn waiting(card: &Card) -> Vec<String> {
    let trees = trees_of(card);
    let name = |tree: &Value| {
        let pull = tree.get("pull").filter(|pull| open(pull))?;
        let number = said(pull.get("number"));
        Some(named((&home_of(tree), &number), pull))
    };
    trees.iter().filter_map(name).collect()
}

fn tried(card: &Card, waiting: &[String]) -> bool {
    let items = card.items().iter().rev();
    let mut since = items.take_while(|item| !person(item));
    since.any(|item| waiting.iter().any(|pull| own(item, MERGES, pull)))
}

fn untried(card: &mut Card, what: &str) {
    card.items_with(|items| {
        let own = |item: &&mut Value| text(item, "kind") == "note" && text(item, ALONE) == what;
        if let Some(note) = items.iter_mut().rev().find(own) {
            set(note, TRIED, Value::Array(Vec::new()));
        }
    });
}

fn mends(card: &Card, what: &str) -> bool {
    wanted(card, what) && tries(card, what) < TRIES
}

fn wanted(card: &Card, what: &str) -> bool {
    let trees = trees_of(card);
    let aimed = |tree: &Value| {
        let pull = tree.get("pull").filter(|pull| open(pull));
        pull.is_none_or(|pull| text(pull, "base") == target(tree))
    };
    trouble(card) == Some(what) && trees.iter().all(aimed)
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
    rests(card) && fits(card) && !tried(card, &waiting(card))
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
            Some(what) if mends(&card, what) => self.mends_pull(id, what),
            Some(_) => {}
            None if level == MERGES && merges(&card) => self.merges_alone(id),
            None => {}
        }
    }

    pub(crate) fn lapses(&self, card: &mut Card, work: &Work) -> bool {
        let Some(what) = fixing::waits_alone(card, work) else {
            return false;
        };
        if self.autonomy(card) != OFF && wanted(card, what) {
            return false;
        }
        fixing::lapsed(card, work, what);
        untried(card, what);
        card.push(noted((PULL, LAPSED), "", &[]));
        true
    }

    fn mends_pull(&self, id: &str, what: &'static str) {
        let _one = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
        let under_way = |cards: &[Card]| cards.iter().filter(|card| fixing::alone(card)).count();
        if self.store.look(under_way) >= AT_ONCE {
            return;
        }
        let now = self.store.get(id);
        let Some(seen) = now.filter(|card| !stale(&self.programs, card)) else {
            return;
        };
        let seen = waiting(&seen);
        let mut line = String::new();
        let begun = self.fixes_alone(id, what, |card| {
            let next = tries(card, what) + 1;
            let moved = waiting(card) != seen;
            if moved || self.autonomy(card) == OFF || !rests(card) || !mends(card, what) {
                return false;
            }
            line = risk::told(card).to_string();
            let words = match (what, line.as_str()) {
                (CONFLICT, "") => {
                    format!("Resolving the conflict on its own, try {next} of {TRIES}")
                }
                (CONFLICT, line) => {
                    format!("Resolving the conflict on its own, try {next} of {TRIES}, risk {line}")
                }
                (_, "") => format!("Fixing the failing checks on its own, try {next} of {TRIES}"),
                (_, line) => {
                    format!(
                        "Fixing the failing checks on its own, try {next} of {TRIES}, risk {line}"
                    )
                }
            };
            let pulls = since(card, what).into_iter().map(|(pull, _)| pull);
            let pulls: Vec<String> = pulls.collect();
            card.push(noted((PULL, &words), what, &pulls));
            true
        });
        if begun {
            let fields = [("what", what), ("risk", line.as_str())];
            let known = if line.is_empty() { 1 } else { 2 };
            self.did(id, FIX, &fields[..known]);
        }
    }
}

fn stale(programs: &Programs, card: &Card) -> bool {
    trees_of(card).iter().any(|tree| {
        let pull = tree.get("pull").filter(|pull| open(pull));
        pull.is_some_and(|pull| {
            let head = text(pull, "head");
            head.is_empty() || syncing::head(programs, &path_of(tree)) != head
        })
    })
}

#[cfg(test)]
mod tests;
