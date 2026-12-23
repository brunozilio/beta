use super::filter::{By, Filter, listed};
use super::ledger::{Kept, Ledger, Line};
use crate::value::{figure, object, string};
use json::Value;
use std::collections::HashMap;
use std::path::Path;

const LISTED: usize = 200;
const EDGES: usize = 121;
const PERIODS: usize = 8;
const DONE: &str = "done";

pub struct Spans {
    edges: Vec<i64>,
    periods: Vec<i64>,
}

impl Spans {
    pub fn asked(query: &str) -> Result<Spans, String> {
        Ok(Spans {
            edges: listed(query, "edges", EDGES)?,
            periods: listed(query, "periods", PERIODS)?,
        })
    }
}

pub struct Wanted {
    parts: [Option<u32>; 4],
    since: i64,
    until: i64,
    by: By,
}

impl Wanted {
    pub fn new(filter: &Filter, kept: &Kept) -> Wanted {
        let given = [&filter.who, &filter.did, &filter.via, &filter.outcome];
        Wanted {
            parts: given.map(|name| kept.names.wanted(name)),
            since: filter.since.unwrap_or(i64::MIN),
            until: filter.until.unwrap_or(i64::MAX),
            by: filter.by,
        }
    }

    fn missed(&self, line: &Line) -> [bool; 4] {
        let given = parts(line);
        std::array::from_fn(|at| self.parts[at].is_some_and(|wanted| wanted != given[at]))
    }
}

impl Wanted {
    fn dated(&self, line: &Line) -> bool {
        (self.since..self.until).contains(&line.at)
    }

    fn hides(&self, line: &Line) -> bool {
        !self.by.holds(line.own, line.agent)
    }

    pub fn holds(&self, line: &Line) -> bool {
        !self.hides(line) && self.dated(line) && !self.missed(line).contains(&true)
    }
}

fn parts(line: &Line) -> [u32; 4] {
    [line.who, line.did, line.via, line.outcome]
}

struct Tally {
    total: u64,
    parts: [HashMap<u32, u64>; 4],
    bars: Vec<(u64, u64)>,
    periods: Vec<u64>,
}

impl Tally {
    fn dated(&mut self, line: &Line, spans: &Spans, done: bool) {
        let after = spans.edges.partition_point(|edge| *edge <= line.at);
        if let Some(bar) = after.checked_sub(1).and_then(|at| self.bars.get_mut(at)) {
            bar.0 += 1;
            bar.1 += u64::from(!done);
        }
        for (count, since) in self.periods.iter_mut().zip(&spans.periods) {
            *count += u64::from(line.at >= *since);
        }
    }

    fn add(&mut self, line: &Line, missed: [bool; 4]) {
        let misses = missed.iter().filter(|missed| **missed).count();
        self.total += u64::from(misses == 0);
        for (at, name) in parts(line).into_iter().enumerate() {
            if misses == 0 || (misses == 1 && missed[at]) {
                *self.parts[at].entry(name).or_default() += 1;
            }
        }
    }
}

fn counted(kept: &Kept, filter: &Filter, spans: &Spans) -> Tally {
    let wanted = Wanted::new(filter, kept);
    let done = kept.names.wanted(DONE);
    let mut tally = Tally {
        total: 0,
        parts: Default::default(),
        bars: vec![(0, 0); spans.edges.len().saturating_sub(1)],
        periods: vec![0; spans.periods.len()],
    };
    for (at, line) in kept.lines.iter().enumerate() {
        if !kept.said(at) || wanted.hides(line) {
            continue;
        }
        let missed = wanted.missed(line);
        if !missed.contains(&true) {
            tally.dated(line, spans, done == Some(line.outcome));
        }
        if wanted.dated(line) {
            tally.add(line, missed);
        }
    }
    tally
}

fn facet(kept: &Kept, counts: &HashMap<u32, u64>, people: bool) -> Value {
    let mut all: Vec<(&str, u32, u64)> = counts
        .iter()
        .map(|(id, count)| (kept.names.of(*id), *id, *count))
        .filter(|(name, _, _)| !name.is_empty())
        .collect();
    all.sort_by(|one, other| other.2.cmp(&one.2).then(one.0.cmp(other.0)));
    let each = |(id, at, count): (&str, u32, u64)| {
        let named = kept
            .people
            .get(&at)
            .filter(|name| people && !name.is_empty());
        object(vec![
            ("id", string(id)),
            ("name", string(named.map_or(id, String::as_str))),
            ("count", figure(count)),
        ])
    };
    Value::Array(all.into_iter().take(LISTED).map(each).collect())
}

fn told(kept: &Kept, tally: &Tally) -> Value {
    let bar = |(all, other): &(u64, u64)| Value::Array(vec![figure(*all), figure(*other)]);
    let oldest = kept.lines.iter().map(|line| line.at).filter(|at| *at > 0);
    let oldest = oldest
        .min()
        .map_or(Value::Null, |at| Value::Number(at as f64));
    let [who, did, via, outcome] = &tally.parts;
    object(vec![
        ("total", figure(tally.total)),
        ("oldest", oldest),
        ("whole", Value::Bool(kept.whole())),
        ("bars", Value::Array(tally.bars.iter().map(bar).collect())),
        (
            "periods",
            Value::Array(tally.periods.iter().map(|count| figure(*count)).collect()),
        ),
        ("who", facet(kept, who, true)),
        ("did", facet(kept, did, false)),
        ("via", facet(kept, via, false)),
        ("outcome", facet(kept, outcome, false)),
    ])
}

pub fn counts(
    ledger: &Ledger,
    file: &Path,
    (filter, spans): (&Filter, &Spans),
) -> Result<Value, String> {
    ledger.read(file, filter, |kept| {
        told(kept, &counted(kept, filter, spans))
    })
}

#[cfg(test)]
mod tests;
