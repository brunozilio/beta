pub(crate) mod fields;
mod helper;
mod transcript;
mod turn;
mod used;

pub use helper::{Helped, helped_from, helped_json};

pub use transcript::{Commit, Seen};
pub use turn::{Ended, RECORD, Stop, Turn, turn_from, turn_json};
pub use used::{Use, use_from, use_json};

use crate::store::JsonFiles;
use json::Value;
use sdk::Message;
use sdk::spend::{Call, Spend, Spent};
use used::History;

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
        let kept = Kept::read(&records);
        if made.is_empty() && kept.quiet(scope.since) && began(&id) < scope.since {
            continue;
        }
        let messages = store.load(&id);
        metrics.sessions += u64::from(messages.is_ok());
        let messages = messages.unwrap_or_default();
        metrics.take(&kept, (began(&id), &messages), scope.since);
        metrics.compactions += compactions(&made);
        calls.extend(made);
    }
    let main = calls.iter().filter(|call| call.part == MAIN);
    metrics.main_output = main.map(|call| call.usage.output.unwrap_or(0)).sum();
    metrics.spent = Spend::new(calls).total();
    metrics
}

struct Kept {
    turns: Vec<Turn>,
    helped: Vec<Helped>,
    uses: Vec<Use>,
}

impl Kept {
    fn read(records: &[Value]) -> Kept {
        Kept {
            turns: records.iter().filter_map(turn_from).collect(),
            helped: records.iter().filter_map(helped_from).collect(),
            uses: records.iter().filter_map(use_from).collect(),
        }
    }

    fn quiet(&self, since: i64) -> bool {
        let turns = self.turns.iter().map(|turn| turn.at);
        let helped = self.helped.iter().map(|done| done.at);
        let uses = self.uses.iter().map(|used| used.at);
        turns.chain(helped).chain(uses).all(|at| at < since)
    }
}

impl Metrics {
    fn take(&mut self, kept: &Kept, (began, messages): (i64, &[Message]), since: i64) {
        let history = History {
            began,
            messages,
            turns: &kept.turns,
            helped: &kept.helped,
            uses: &kept.uses,
        };
        self.seen.resources(history.used(since));
        self.seen.merge(Seen::read(messages).without_resources());
        for done in kept.helped.iter().filter(|done| done.at >= since) {
            added(&mut self.agents, vec![(done.agent.clone(), 1)]);
            self.helpers.merge(done.seen.clone());
            self.seen.merge(done.seen.clone().without_resources());
        }
        let turns = kept.turns.iter().filter(|turn| turn.at >= since);
        self.turns.extend(turns.cloned());
    }
}

impl Seen {
    fn resources(&mut self, other: Seen) {
        added(&mut self.tools, other.tools);
        added(&mut self.skills, other.skills);
    }

    fn without_resources(self) -> Seen {
        Seen {
            tools: Vec::new(),
            skills: Vec::new(),
            ..self
        }
    }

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
