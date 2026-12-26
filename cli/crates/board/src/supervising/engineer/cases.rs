use super::misses::{LOOP, Miss};
use super::telling::concluded;
use crate::card::Card;
use crate::guarding::busy;
use crate::lanes::queued;
use crate::tasks::trees_of;
use crate::value::{figure, holds, list, object, set, string, text, whole};
use json::Value;

pub const CARD: &str = "card";
pub const STATE: &str = "state";
pub const OPEN: &str = "open";
pub const DISMISSED: &str = "dismissed";
pub const SOLVED: &str = "solved";
pub const AHEAD: &str = "ahead";
pub const CLOSED: &str = "closedAt";
pub const FADED: &str = "faded";
const TASKS: usize = 20;
const QUIET: u64 = 3 * 24 * 60 * 60 * 1000;
const MOST: usize = 300;
const SPREAD: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Line,
    Working,
    Yours,
    Closed,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Line => "line",
            Phase::Working => "working",
            Phase::Yours => "yours",
            Phase::Closed => "closed",
        }
    }
}

fn landed(card: &Card) -> bool {
    let trees = trees_of(card);
    let pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    let mut pulls = pulls.filter(|pull| **pull != Value::Null).peekable();
    pulls.peek().is_some() && pulls.all(|pull| text(pull, "state") == "MERGED")
}

pub fn phase(case: &Value, card: Option<&Card>) -> Phase {
    if text(case, STATE) != OPEN {
        return Phase::Closed;
    }
    if text(case, CARD).is_empty() {
        return Phase::Line;
    }
    match card {
        None => Phase::Closed,
        Some(card) if card.is("column", "done") || landed(card) => Phase::Closed,
        Some(card) if card.is("state", "waiting") => Phase::Yours,
        Some(card) if card.works() || busy(card).is_some() || queued(card) => Phase::Working,
        Some(_) => Phase::Yours,
    }
}

fn needs(card: &Card) -> bool {
    card.is("state", "waiting") || card.is("state", "failed") || card.is("column", "review")
}

pub fn quiet(case: &Value, card: Option<&Card>, (now, opened): (u64, u64)) -> bool {
    let last = whole(case, "last").unwrap_or(0).unsigned_abs();
    let still = match phase(case, card) {
        Phase::Line => !holds(case.get(AHEAD)),
        Phase::Yours => card.is_some_and(|card| !needs(card) && concluded(card)),
        _ => false,
    };
    still && opened > last && now.saturating_sub(last) >= QUIET
}

fn began(miss: &Miss) -> Value {
    object(vec![
        ("key", string(miss.key())),
        ("kind", string(miss.kind)),
        ("tool", string(&miss.tool)),
        ("why", string(&miss.why)),
        ("exits", Value::Bool(miss.exits)),
        (STATE, string(OPEN)),
        (CARD, string("")),
        ("times", figure(0)),
        ("first", figure(miss.at)),
        ("last", figure(miss.at)),
        ("tasks", Value::Array(Vec::new())),
    ])
}

fn counted(case: &mut Value, miss: &Miss) {
    let times = whole(case, "times").unwrap_or(0).unsigned_abs();
    set(case, "times", figure(times + 1));
    set(case, "last", figure(miss.at));
    set(case, "why", string(&miss.why));
    let mut tasks = list(case, "tasks").to_vec();
    tasks.retain(|task| text(task, "id") != miss.card);
    tasks.push(object(vec![
        ("id", string(&miss.card)),
        ("title", string(&miss.title)),
    ]));
    let over = tasks.len().saturating_sub(TASKS);
    set(case, "tasks", Value::Array(tasks.split_off(over)));
}

pub fn reopened(case: &mut Value) {
    set(case, STATE, string(OPEN));
    set(case, CARD, string(""));
    set(case, AHEAD, Value::Bool(false));
    set(case, FADED, Value::Bool(false));
}

fn back(case: &Value, miss: &Miss, opened: u64) -> bool {
    let closed = whole(case, CLOSED).unwrap_or(0).unsigned_abs();
    let since = match holds(case.get(FADED)) {
        true => closed,
        false if opened > closed => opened,
        false => return false,
    };
    text(case, STATE) == SOLVED && miss.at > since
}

pub fn noted(cases: &mut Vec<Value>, miss: &Miss, opened: u64) {
    let key = miss.key();
    let at = cases.iter().position(|case| text(case, "key") == key);
    let at = at.unwrap_or_else(|| {
        cases.push(began(miss));
        cases.len() - 1
    });
    if back(&cases[at], miss, opened) {
        reopened(&mut cases[at]);
    }
    counted(&mut cases[at], miss);
}

pub fn trimmed(cases: &mut Vec<Value>) {
    cases.sort_by_key(|case| {
        let last = whole(case, "last").unwrap_or(0);
        (text(case, STATE) != OPEN, std::cmp::Reverse(last))
    });
    cases.truncate(MOST);
}

fn ready(case: &Value, opened: u64) -> bool {
    let spread = list(case, "tasks").len() >= SPREAD;
    let fresh = whole(case, "last").unwrap_or(0).unsigned_abs() >= opened;
    holds(case.get(AHEAD)) || spread || (fresh && !holds(case.get("exits")))
}

fn weight(case: &Value) -> (bool, bool, usize, i64) {
    (
        holds(case.get(AHEAD)),
        text(case, "kind") == LOOP,
        list(case, "tasks").len(),
        whole(case, "times").unwrap_or(0),
    )
}

pub fn next(cases: &[Value], opened: u64) -> Option<&Value> {
    let waits = |case: &&Value| phase(case, None) == Phase::Line && ready(case, opened);
    cases.iter().filter(waits).max_by_key(|case| weight(case))
}
