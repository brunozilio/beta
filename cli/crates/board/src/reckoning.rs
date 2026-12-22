use crate::card::Card;
use crate::flow::Flow;
use crate::tally;
use crate::value::{figure, list, object, text};
use json::Value;
use sdk::spend::{Spend, call_from};
use std::fs;
use std::path::Path;

const SESSIONS: &str = "sessions";
const RECORD: &str = "record";

fn plain(id: &str) -> bool {
    let known = |each: char| each.is_ascii_alphanumeric() || matches!(each, '-' | '_');
    !id.is_empty() && id.chars().all(known)
}

fn usage(home: &Path, id: &str) -> Option<Value> {
    if !plain(id) {
        return None;
    }
    let kept = fs::read_to_string(home.join(SESSIONS).join(format!("{id}.usage"))).ok()?;
    let lines = kept.lines().filter_map(|line| json::parse(line).ok());
    let calls = lines.filter(|line| line.get(RECORD).is_none());
    let spend = Spend::new(calls.map(|line| call_from(&line)).collect());
    let total = spend.total();
    let known = spend.calls().iter().all(|call| call.cost.is_some());
    (total.calls > 0).then(|| {
        object(vec![
            ("input", figure(total.input)),
            ("cache_read", figure(total.cache_read)),
            ("cache_write", figure(total.cache_write)),
            ("output", figure(total.output)),
            ("cost", Value::Number(total.cost.unwrap_or(0.0))),
            ("priced", Value::Bool(known)),
        ])
    })
}

fn found(home: &Path, card: &Card) -> Vec<(String, Value)> {
    let own = card.text("session");
    let clock = card.0.get("clock");
    let due = clock.and_then(|clock| clock.get("due")) == Some(&Value::Bool(true));
    let spent = card.0.get("spent").unwrap_or(&Value::Null);
    let kept = list(spent, "sessions");
    let short = kept.iter().filter(|each| !tally::full(each));
    let mut ids: Vec<&str> = short.map(|each| text(each, "id")).collect();
    let counted = kept.iter().any(|each| text(each, "id") == own);
    if (due || !counted) && !ids.contains(&own) {
        ids.push(own);
    }
    let read = |id: &str| Some((id.to_string(), usage(home, id)?));
    ids.into_iter().filter_map(read).collect()
}

fn reckoned(card: &mut Card, found: Vec<(String, Value)>) {
    for (session, usage) in found {
        tally::settled(card, &session, usage);
    }
    if tally::stale(card) {
        tally::reread(card);
    }
}

impl Flow {
    pub(crate) fn reckon(&self) {
        for card in self.store.all() {
            let found = found(&self.delivery.home, &card);
            if !found.is_empty() || tally::stale(&card) {
                let work = |card: &mut Card| reckoned(card, found);
                self.store.changed((card.id(), false), work);
            }
        }
    }
}

#[cfg(test)]
mod tests;
