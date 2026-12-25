use super::failing;
use crate::asks::pending;
use crate::card::Card;
use crate::lanes::queued;
use crate::opinion::mending;
use crate::tasks::trees_of;
use crate::trouble::conflicting;
use crate::value::{cut, list, text, whole};
use json::Value;

const EVIDENCE: usize = 300;
const ROUNDS: usize = 5;
const WAIT: i64 = 30 * 60 * 1000;
const ANSWER: i64 = 10 * 60 * 1000;
const UNREAD: f64 = 7.0 * 24.0 * 60.0 * 60.0 * 1000.0;
const TIMES: f64 = 3.0;
const LEAST: f64 = 20.0;
const ENOUGH: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub signal: &'static str,
    pub subject: String,
    pub title: String,
    pub evidence: String,
    pub last: Option<Last>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Last {
    pub card: String,
    pub at: u64,
}

impl Seen {
    pub fn key(&self) -> String {
        format!("{}:{}", self.signal, self.subject)
    }
}

fn of(card: &Card, signal: &'static str, evidence: &str) -> Seen {
    Seen {
        signal,
        subject: card.id().to_string(),
        title: card.text("title").to_string(),
        evidence: cut(evidence.trim(), EVIDENCE),
        last: None,
    }
}

fn failure(card: &Card) -> Option<Seen> {
    let last = card.items().iter().rev();
    let last = last.clone().find(|item| text(item, "kind") == "error");
    let why = last.map_or("the task failed", |item| text(item, "text"));
    card.is("state", "failed").then(|| of(card, "failure", why))
}

fn conflict(card: &Card) -> Option<Seen> {
    let trees = trees_of(card);
    let pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    let urls: Vec<&str> = pulls
        .filter(|pull| conflicting(pull))
        .map(|pull| text(pull, "url"))
        .collect();
    (!urls.is_empty()).then(|| of(card, "conflict", &urls.join(" ")))
}

fn unread(card: &Card) -> Option<Seen> {
    let opinion = card.0.get("opinion")?;
    let left = whole(opinion, "left").filter(|left| *left > 0)?;
    let dropped = list(opinion, "dropped").iter().filter_map(Value::as_str);
    let dropped: Vec<&str> = dropped.collect();
    let said = format!(
        "{left} points of the review were left out. {}",
        dropped.join(" ")
    );
    let done = text(opinion, "state") == "done" && card.is("column", "review");
    done.then(|| of(card, "unread", &said))
}

fn rounds(card: &Card) -> Option<Seen> {
    let since = card.items().iter().rev();
    let since = since.take_while(|item| text(item, "kind") != "user");
    let count = since.filter(|item| text(item, "kind") == "review").count();
    let said = format!("{count} reviews in a row since a person last wrote");
    (count >= ROUNDS).then(|| of(card, "rounds", &said))
}

fn stopped(card: &Card) -> Option<Seen> {
    let (after, left) = mending::stopped(card)?;
    let grave = left.iter().filter(|each| mending::serious(each)).count();
    let titles: Vec<&str> = left.iter().map(|each| text(each, "title")).collect();
    let said = format!(
        "the review stopped after {after} rounds with {} points open, {grave} of them serious. {}",
        left.len(),
        titles.join("; ")
    );
    let rests = card.is("state", "idle") && card.is("column", "review");
    rests.then(|| of(card, "stopped", &said))
}

fn shipped(card: &Card, now: u64) -> Option<Seen> {
    let opinion = card.0.get("opinion")?;
    let open = |each: &&Value| {
        let gone = each.get("gone") == Some(&Value::Bool(true));
        text(each, "state") == "open" && !gone && mending::serious(each)
    };
    let grave: Vec<&Value> = list(opinion, "findings").iter().filter(open).collect();
    let read = opinion.get("at").and_then(Value::as_f64).unwrap_or(0.0);
    let fresh = read + UNREAD >= now as f64;
    let unread = whole(opinion, "left").filter(|left| fresh && *left > 0);
    let unread = unread.unwrap_or(0);
    let titles: Vec<&str> = grave.iter().map(|each| text(each, "title")).collect();
    let said = format!(
        "shipped with {} serious points of the review open and {unread} never read. {}",
        grave.len(),
        titles.join("; ")
    );
    let stands = card.is("column", "done") && (!grave.is_empty() || unread > 0);
    stands.then(|| of(card, "shipped", &said))
}

fn waiting(card: &Card, now: u64) -> Option<Seen> {
    let lane = card.0.get("lane").filter(|_| queued(card))?;
    let waited = now as i64 - whole(lane, "at")?;
    let said = format!("in the queue for {} minutes", waited / 60_000);
    (waited >= WAIT).then(|| of(card, "waiting", &said))
}

fn asks(card: &Card, now: u64) -> Option<Seen> {
    let asked = pending(card, None).filter(|asked| text(asked, "ask") != "review")?;
    let waited = now as i64 - whole(asked, "at")?;
    let about = [text(asked, "tool"), text(asked, "reason")].join(" ");
    let said = format!(
        "waiting for a person for {} minutes. {about}",
        waited / 60_000
    );
    let stands = card.is("state", "waiting") && waited >= ANSWER;
    stands.then(|| of(card, "asks", &said))
}

pub fn cost(card: &Card) -> Option<f64> {
    let spent = card.0.get("spent")?.get("cost")?.as_f64()?;
    (spent.is_finite() && spent > 0.0).then_some(spent)
}

fn costly(cards: &[Card]) -> Vec<Seen> {
    let mut all: Vec<f64> = cards.iter().filter_map(cost).collect();
    if all.len() < ENOUGH {
        return Vec::new();
    }
    all.sort_by(f64::total_cmp);
    let usual = all[all.len() / 2];
    let high = |card: &Card| {
        let spent = cost(card).filter(|spent| *spent >= LEAST && *spent >= usual * TIMES)?;
        let said = format!("cost ${spent:.2}, and the usual task ${usual:.2}");
        Some(of(card, "cost", &said))
    };
    let open = cards.iter().filter(|card| !card.is("column", "done"));
    open.filter_map(high).collect()
}

pub fn all(cards: &[Card], (now, low): (u64, bool)) -> Vec<Seen> {
    let open = cards.iter().filter(|card| !card.is("column", "done"));
    let each = |card: &Card| {
        let found = [
            failure(card),
            conflict(card),
            unread(card),
            rounds(card),
            stopped(card),
            waiting(card, now),
            asks(card, now),
        ];
        found.into_iter().flatten().collect::<Vec<_>>()
    };
    let mut seen: Vec<Seen> = open.flat_map(each).collect();
    seen.extend(cards.iter().filter_map(|card| shipped(card, now)));
    seen.extend(costly(cards));
    seen.extend(failing::shared(cards, now));
    seen.extend(low.then(|| Seen {
        signal: "disk",
        subject: "server".to_string(),
        title: "The server is short of disk space".to_string(),
        evidence: "nothing new starts until builds are cleared".to_string(),
        last: None,
    }));
    seen
}
