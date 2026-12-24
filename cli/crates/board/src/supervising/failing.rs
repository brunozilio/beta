use super::signals::Seen;
use crate::card::Card;
use crate::value::{list, text, whole};
use json::Value;
use std::collections::{BTreeMap, BTreeSet};

const TASKS: usize = 2;
const NAME: usize = 200;
const RECENT: i64 = 12 * 60 * 60 * 1000;

fn failed(item: &Value, now: u64) -> bool {
    let recent = whole(item, "at").is_some_and(|at| at >= now as i64 - RECENT);
    let tests = item.get("tests").and_then(|tests| tests.get("ok"));
    recent && tests == Some(&Value::Bool(false))
}

fn named(line: &str) -> Option<&str> {
    let name = line.trim().strip_prefix("test ")?;
    let name = name.strip_suffix(" ... FAILED")?.trim();
    let plain = !name.is_empty() && name.len() <= NAME && !name.contains(char::is_whitespace);
    plain.then_some(name)
}

pub fn shared(cards: &[Card], now: u64) -> Vec<Seen> {
    let mut all: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for card in cards.iter().filter(|card| !card.is("column", "done")) {
        let items = list(&card.0, "items")
            .iter()
            .filter(|item| failed(item, now));
        for name in items.flat_map(|item| text(item, "output").lines().filter_map(named)) {
            all.entry(name).or_default().insert(card.text("title"));
        }
    }
    let shared = all.into_iter().filter(|(_, tasks)| tasks.len() >= TASKS);
    let each = |(name, tasks): (&str, BTreeSet<&str>)| Seen {
        signal: "test",
        subject: name.to_string(),
        title: format!("The same test failed in {} tasks", tasks.len()),
        evidence: tasks.into_iter().collect::<Vec<_>>().join("; "),
    };
    shared.map(each).collect()
}
