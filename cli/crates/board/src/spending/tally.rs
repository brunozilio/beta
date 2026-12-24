use super::filter::{Filter, NONE};
use super::line::{From, Key, Session, Sum};
use super::models;
use super::shelf::Held;
use super::ties::{Tie, Ties};
use std::collections::HashMap;

pub struct Row {
    pub at: i64,
    pub tie: Tie,
    pub model: String,
    pub parts: [String; 4],
    pub marked: bool,
    pub sum: Sum,
}

pub fn account(from: From, provider: &str, person: &str) -> String {
    match from {
        From::Own => format!("own:{provider}:{person}"),
        From::Server => format!("server:{provider}"),
        From::Unknown => format!("unknown:{provider}"),
    }
}

fn row(ties: &Ties, (tie, session): (Tie, &Session), (key, sum): (&Key, &Sum)) -> Row {
    let person = ties.person(tie, session, key);
    let from = ties.from(tie, key);
    let whose = if key.by.is_empty() { person } else { &key.by };
    let parts = [
        person.to_string(),
        ties.squad(tie).to_string(),
        account(from, models::provider(&key.model), whose),
        models::plain(&key.model),
    ];
    Row {
        at: key.at,
        tie,
        model: models::bare(&key.model).to_string(),
        parts,
        marked: key.from != From::Unknown,
        sum: *sum,
    }
}

pub fn rows(held: &Held, ties: &Ties, only: Option<&str>) -> Vec<Row> {
    let unfiled = ties.unfiled(held);
    let kept = held.all();
    let all = kept.chain(unfiled.iter().map(|(id, session)| (id.as_str(), session)));
    let mut rows = Vec::new();
    for (id, session) in all {
        let tie = ties.of(id, session);
        let each = session.used.iter();
        let each = each.map(|used| row(ties, (tie, session), used));
        rows.extend(each.filter(|row| only.is_none_or(|only| row.parts[0] == only)));
    }
    rows
}

#[derive(Default)]
pub struct Tally {
    pub total: Sum,
    pub tied: Sum,
    pub tasks: HashMap<usize, Sum>,
    pub deleted: Sum,
    pub apart: Sum,
    pub parts: [HashMap<String, Sum>; 4],
    pub names: HashMap<String, String>,
    pub bars: Vec<HashMap<String, Sum>>,
    pub series: HashMap<String, Sum>,
    pub oldest: Option<i64>,
    pub marked: Option<i64>,
}

fn earliest(kept: &mut Option<i64>, at: i64) {
    *kept = Some(kept.map_or(at, |before| before.min(at)));
}

impl Tally {
    fn charted(&mut self, row: &Row, edges: &[i64]) {
        let after = edges.partition_point(|edge| *edge <= row.at);
        let bar = after.checked_sub(1).and_then(|at| self.bars.get_mut(at));
        if let Some(bar) = bar {
            bar.entry(row.parts[2].clone()).or_default().add(&row.sum);
        }
    }

    fn placed(&mut self, row: &Row) {
        self.total.add(&row.sum);
        match row.tie {
            Tie::Task(at) => {
                self.tied.add(&row.sum);
                self.tasks.entry(at).or_default().add(&row.sum);
            }
            Tie::Deleted => self.deleted.add(&row.sum),
            Tie::Apart => self.apart.add(&row.sum),
        }
    }

    fn take(&mut self, row: &Row, filter: &Filter) {
        earliest(&mut self.oldest, row.at);
        if row.marked {
            earliest(&mut self.marked, row.at);
        }
        let series = self.series.entry(row.parts[2].clone());
        series.or_default().add(&row.sum);
        if row.parts[3] != NONE {
            let name = self.names.entry(row.parts[3].clone());
            name.or_insert_with(|| row.model.clone());
        }
        let missed = filter.missed(&row.parts);
        if !missed.contains(&true) {
            self.charted(row, &filter.edges);
        }
        if !filter.dated(row.at) {
            return;
        }
        if !missed.contains(&true) {
            self.placed(row);
        }
        let misses = missed.iter().filter(|missed| **missed).count();
        for (at, name) in row.parts.iter().enumerate() {
            if misses == 0 || (misses == 1 && missed[at]) {
                self.parts[at]
                    .entry(name.clone())
                    .or_default()
                    .add(&row.sum);
            }
        }
    }

    pub fn of(rows: &[Row], filter: &Filter) -> Tally {
        let mut tally = Tally {
            bars: vec![HashMap::new(); filter.edges.len().saturating_sub(1)],
            ..Tally::default()
        };
        let counted = |row: &&Row| !filter.tasks || row.tie != Tie::Apart;
        for row in rows.iter().filter(counted) {
            tally.take(row, filter);
        }
        tally
    }
}

#[cfg(test)]
mod tests;
