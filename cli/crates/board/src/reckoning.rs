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
    (total.calls > 0).then(|| {
        object(vec![
            ("input", figure(total.input)),
            ("output", figure(total.output)),
            ("cost", Value::Number(total.cost.unwrap_or(0.0))),
        ])
    })
}

fn owing(card: &Card) -> bool {
    let session = card.text("session");
    let clock = card.0.get("clock");
    let due = clock.and_then(|clock| clock.get("due")) == Some(&Value::Bool(true));
    let spent = card.0.get("spent").unwrap_or(&Value::Null);
    let counted = list(spent, "sessions")
        .iter()
        .any(|each| text(each, "id") == session);
    !session.is_empty() && (due || !counted)
}

fn reckoned(card: &mut Card, usage: Option<Value>) {
    if let Some(usage) = usage {
        let session = card.text("session").to_string();
        tally::settled(card, &session, usage);
    }
    if tally::stale(card) {
        tally::reread(card);
    }
}

impl Flow {
    pub(crate) fn reckon(&self) {
        for card in self.store.all() {
            let owed = owing(&card).then(|| usage(&self.delivery.home, card.text("session")));
            let owed = owed.flatten();
            if owed.is_some() || tally::stale(&card) {
                let work = |card: &mut Card| reckoned(card, owed);
                self.store.changed((card.id(), false), work);
            }
        }
    }
}

#[cfg(test)]
mod tests;
