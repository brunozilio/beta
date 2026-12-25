use super::filter::Filter;
use super::line::{Session, Used};
use super::shelf::Held;
use super::ties::{Tie, Ties, squad_of};
use crate::card::Card;
use crate::people::Person;
use crate::tasks::trees_of;
use crate::value::{figure, object, said, text, whole};
use json::Value;
use sdk::estimate::text_tokens;
use std::collections::{HashMap, HashSet};

const BLOCKED: &str = "blocked by the ";
const MEMORY: &str = "/memory/";
const STOPPED: &str = "stopped";
const REVIEWS: usize = 500;

#[derive(Default)]
struct Work {
    tasks: HashSet<usize>,
    turns: u64,
    touched: u64,
    calls: u64,
    errors: u64,
    blocked: u64,
    reads: u64,
    writes: u64,
    visible: u64,
    opened: u64,
    merged: u64,
    closed: u64,
    reviews: Vec<i64>,
    stops: [u64; 4],
    used: Used,
}

const STOPS: [&str; 4] = ["error", "interrupted", "question", "permission"];

enum Seen<'a> {
    Tool(&'a Value),
    Words(u64),
    Turn(bool),
    Stop(usize),
    Opened(bool),
    Merged(Option<i64>),
}

impl Work {
    fn tool(&mut self, item: &Value) {
        let input = item.get("input").unwrap_or(&Value::Null);
        self.calls += 1;
        self.visible += text_tokens(input.to_json().len());
        let remembered = said(input.get("file_path")).contains(MEMORY);
        match text(item, "name") {
            "Read" if remembered => self.reads += 1,
            "Write" | "Edit" if remembered => self.writes += 1,
            _ => {}
        }
        let output = text(item, "output");
        if text(item, "status") != "failed" {
            return;
        }
        if output.starts_with(BLOCKED) {
            self.blocked += 1;
        } else if !refused(output) {
            self.errors += 1;
        }
    }

    fn take(&mut self, at: usize, seen: &Seen) {
        self.tasks.insert(at);
        match seen {
            Seen::Tool(item) => self.tool(item),
            Seen::Words(tokens) => self.visible += tokens,
            Seen::Turn(touched) => {
                self.turns += 1;
                self.touched += u64::from(*touched);
            }
            Seen::Stop(why) => self.stops[*why] += 1,
            Seen::Opened(closed) => {
                self.opened += 1;
                self.closed += u64::from(*closed);
            }
            Seen::Merged(took) => {
                self.merged += 1;
                self.reviews.extend(took);
            }
        }
    }

    fn value(mut self) -> Value {
        self.reviews.truncate(REVIEWS);
        let used = &self.used;
        let shown = self.visible;
        let (stops, reviews) = (self.stops, self.reviews);
        let stops = STOPS.into_iter().zip(stops.map(figure)).collect();
        let reviews = reviews.iter().map(|took| Value::Number(*took as f64));
        let count = |tokens: f64| Value::Number(tokens);
        object(vec![
            ("tasks", figure(self.tasks.len() as u64)),
            ("turns", figure(self.turns)),
            ("touched", figure(self.touched)),
            ("steps", figure(used.steps)),
            ("compactions", figure(used.compactions)),
            ("calls", figure(self.calls + used.helped.calls)),
            ("errors", figure(self.errors + used.helped.errors)),
            ("blocked", figure(self.blocked + used.helped.blocked)),
            ("reads", figure(self.reads + used.helped.reads)),
            ("writes", figure(self.writes + used.helped.writes)),
            ("prompt", count(used.prompt)),
            ("cacheable", count(used.cacheable)),
            ("cached", count(used.cached)),
            ("output", count(used.output)),
            ("reasoning", count((used.said - shown as f64).max(0.0))),
            ("opened", figure(self.opened)),
            ("merged", figure(self.merged)),
            ("closed", figure(self.closed)),
            ("reviews", Value::Array(reviews.collect())),
            ("stops", object(stops)),
        ])
    }
}

pub fn refused(output: &str) -> bool {
    let mut words = output.split(' ');
    let start = [words.next(), words.next()].map(Option::unwrap_or_default);
    matches!(start, ["the", "person"] | ["this", "call"])
}

fn by_person(ask: &Value) -> bool {
    let server = Person::server().id;
    let by = ask.get("by").map_or("", |by| text(by, "id"));
    text(ask, "status") == "answered" && by != server
}

#[derive(Default)]
struct Walk {
    touched: bool,
    opened: HashMap<String, i64>,
    closed: HashSet<String>,
}

impl Walk {
    fn of(card: &Card) -> Walk {
        let trees = trees_of(card);
        let pulls = trees.iter().chain([&card.0]);
        let pulls = pulls.filter_map(|each| each.get("pull"));
        let closed = pulls.filter(|pull| text(pull, "state") == "CLOSED");
        Walk {
            closed: closed.map(|pull| said(pull.get("url"))).collect(),
            ..Walk::default()
        }
    }

    fn asked(&mut self, item: &Value) -> Option<Seen<'static>> {
        let why = STOPS.iter().position(|why| *why == text(item, "ask"))?;
        self.touched |= by_person(item);
        Some(Seen::Stop(why))
    }

    fn pulled(&mut self, item: &Value, at: i64) -> Option<Seen<'static>> {
        let which = said(item.get("url"));
        match text(item, "event") {
            "opened" => {
                let closed = self.closed.contains(&which);
                self.opened.insert(which, at);
                Some(Seen::Opened(closed))
            }
            "merged" => {
                let took = self.opened.remove(&which).map(|since| at - since);
                Some(Seen::Merged(took))
            }
            _ => None,
        }
    }

    fn seen<'a>(&mut self, item: &'a Value, at: i64) -> [Option<Seen<'a>>; 2] {
        let one = |seen| [Some(seen), None];
        match text(item, "kind") {
            "tool" => one(Seen::Tool(item)),
            "text" => one(Seen::Words(text_tokens(text(item, "text").len()))),
            "ask" => [self.asked(item), None],
            "pull" => [self.pulled(item, at), None],
            "result" => one(Seen::Turn(std::mem::take(&mut self.touched))),
            "error" => {
                let why = usize::from(text(item, "text") == STOPPED);
                let turn = Seen::Turn(std::mem::take(&mut self.touched));
                [Some(turn), Some(Seen::Stop(why))]
            }
            _ => [None, None],
        }
    }
}

pub struct Worked {
    total: Work,
    bars: Vec<Work>,
}

impl Worked {
    pub fn of(cards: &[Card], (held, ties): (&Held, &Ties), filter: &Filter) -> Worked {
        let count = filter.edges.len().saturating_sub(1);
        let mut worked = Worked {
            total: Work::default(),
            bars: std::iter::repeat_with(Work::default).take(count).collect(),
        };
        let wanted = |at: usize| {
            let squad = &filter.parts[1];
            squad.is_empty() || squad == squad_of(&cards[at])
        };
        for (which, card) in cards.iter().enumerate().filter(|(at, _)| wanted(*at)) {
            let mut walk = Walk::of(card);
            for item in card.items() {
                let Some(at) = whole(item, "at") else {
                    continue;
                };
                for seen in walk.seen(item, at).into_iter().flatten() {
                    worked.each(filter, at, |work| work.take(which, &seen));
                }
            }
        }
        let unfiled = ties.unfiled(held);
        let kept = unfiled.iter().map(|(id, session)| (id.as_str(), session));
        for (id, session) in held.all().chain(kept) {
            if let Tie::Task(which) = ties.of(id, session)
                && wanted(which)
            {
                worked.used((which, ties.own(id)), session, filter);
            }
        }
        worked
    }

    fn used(&mut self, (which, own): (usize, bool), session: &Session, filter: &Filter) {
        let called = session.used.iter().map(|(key, sum)| (key.at, &sum.used));
        let aside = session.aside.iter().map(|(at, used)| (*at, used));
        for (at, used) in called.chain(aside) {
            self.each(filter, at, |work| {
                work.tasks.insert(which);
                work.used.add(used, own);
            });
        }
    }

    fn each(&mut self, filter: &Filter, at: i64, mut work: impl FnMut(&mut Work)) {
        if filter.dated(at) {
            work(&mut self.total);
        }
        let after = filter.edges.partition_point(|edge| *edge <= at);
        let bar = after.checked_sub(1).and_then(|at| self.bars.get_mut(at));
        if let Some(bar) = bar {
            work(bar);
        }
    }

    pub fn value(self) -> Value {
        let bars = self.bars.into_iter().map(Work::value).collect();
        object(vec![
            ("total", self.total.value()),
            ("bars", Value::Array(bars)),
        ])
    }
}

#[cfg(test)]
mod tests;
