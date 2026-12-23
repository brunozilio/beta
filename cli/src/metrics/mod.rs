mod dropped;
pub(crate) mod fields;
mod helper;
mod transcript;
mod turn;

pub use dropped::dropped;
pub use helper::{Helped, dropped_from, dropped_json, helped_from, helped_json};

pub use transcript::{Commit, Seen};
pub use turn::{Ended, RECORD, Stop, Turn, turn_from, turn_json};

use crate::store::JsonFiles;
use sdk::spend::{Call, Spend, Spent};

const COMPACT: &str = "compact";
const MAIN: &str = "main";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope<'a> {
    pub since: i64,
    pub only: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Metrics {
    pub sessions: u64,
    pub spent: Spent,
    pub main_output: u64,
    pub compactions: u64,
    pub seen: Seen,
    pub helpers: Seen,
    pub agents: Vec<(String, u64)>,
    pub turns: Vec<Turn>,
}

impl Metrics {
    pub fn reasoning(&self) -> u64 {
        let visible = self.seen.visible.saturating_sub(self.helpers.visible);
        self.main_output.saturating_sub(visible)
    }

    pub fn resolved(&self) -> usize {
        let resolved = self.turns.iter().filter(|turn| turn.stop.resolved());
        resolved.count()
    }
}

fn began(id: &str) -> i64 {
    let ms = id.split('-').next().and_then(|ms| ms.parse().ok());
    ms.unwrap_or(0)
}

fn compactions(calls: &[Call]) -> u64 {
    let mut count = 0;
    let mut previous = "";
    for call in calls {
        if call.part == COMPACT && previous != COMPACT {
            count += 1;
        }
        previous = &call.part;
    }
    count
}

pub fn gather(store: &JsonFiles, scope: &Scope) -> Metrics {
    let mut metrics = Metrics::default();
    let mut calls = Vec::new();
    for id in store.conversations() {
        if scope.only.is_some_and(|only| only != id) {
            continue;
        }
        let mut made = store.calls(&id);
        made.retain(|call| call.at >= scope.since);
        let records = store.records(&id);
        let turns = records.iter().filter_map(turn_from);
        let turns: Vec<Turn> = turns.filter(|turn| turn.at >= scope.since).collect();
        let helped = records.iter().filter_map(helped_from);
        let helped: Vec<Helped> = helped.filter(|done| done.at >= scope.since).collect();
        let lost = records.iter().filter_map(dropped_from);
        let lost: Vec<(i64, Seen)> = lost.filter(|(at, _)| *at >= scope.since).collect();
        let quiet = made.is_empty() && turns.is_empty() && helped.is_empty() && lost.is_empty();
        if quiet && began(&id) < scope.since {
            continue;
        }
        if let Ok(messages) = store.load(&id) {
            metrics.sessions += 1;
            let older = store.before(&id, &messages, scope.since);
            metrics.seen.merge(Seen::read(&messages[older..]));
        }
        for (_, seen) in lost {
            metrics.seen.merge(seen);
        }
        for done in helped {
            added(&mut metrics.agents, vec![(done.agent, 1)]);
            metrics.helpers.merge(done.seen.clone());
            metrics.seen.merge(done.seen);
        }
        metrics.compactions += compactions(&made);
        metrics.turns.extend(turns);
        calls.extend(made);
    }
    let main = calls.iter().filter(|call| call.part == MAIN);
    metrics.main_output = main.map(|call| call.usage.output.unwrap_or(0)).sum();
    metrics.spent = Spend::new(calls).total();
    metrics
}

impl Seen {
    pub fn merge(&mut self, other: Seen) {
        let sums = [
            (&mut self.turns, other.turns),
            (&mut self.steps, other.steps),
            (&mut self.calls, other.calls),
            (&mut self.errors, other.errors),
            (&mut self.declined, other.declined),
            (&mut self.cancelled, other.cancelled),
            (&mut self.unattended, other.unattended),
            (&mut self.asked, other.asked),
            (&mut self.intervened, other.intervened),
            (&mut self.memory_reads, other.memory_reads),
            (&mut self.memory_writes, other.memory_writes),
            (&mut self.visible, other.visible),
        ];
        for (sum, more) in sums {
            *sum += more;
        }
        added(&mut self.tools, other.tools);
        added(&mut self.skills, other.skills);
        added(&mut self.blocked, other.blocked);
        self.commits.extend(other.commits);
        self.pulls.extend(other.pulls);
    }
}

fn added(counts: &mut Vec<(String, u64)>, more: Vec<(String, u64)>) {
    for (name, count) in more {
        match counts.iter_mut().find(|(known, _)| *known == name) {
            Some((_, sum)) => *sum += count,
            None => counts.push((name, count)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
}

#[cfg(test)]
mod tests;
