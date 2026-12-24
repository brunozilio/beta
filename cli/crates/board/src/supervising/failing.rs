use super::signals::{Last, Seen};
use crate::card::Card;
use crate::value::{list, text, whole};
use json::Value;
use std::collections::BTreeMap;

pub const TEST: &str = "test";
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

type Tasks<'a> = BTreeMap<&'a str, (u64, &'a Card)>;

fn seen((name, tasks): (&str, Tasks)) -> Seen {
    let last = tasks.values().max_by_key(|(at, _)| *at);
    Seen {
        signal: TEST,
        subject: name.to_string(),
        title: format!("The same test failed in {} tasks", tasks.len()),
        evidence: tasks.keys().copied().collect::<Vec<_>>().join("; "),
        last: last.map(|(at, card)| Last {
            card: card.id().to_string(),
            at: *at,
        }),
    }
}

pub fn shared(cards: &[Card], now: u64) -> Vec<Seen> {
    let mut all: BTreeMap<&str, Tasks> = BTreeMap::new();
    for card in cards.iter().filter(|card| !card.is("column", "done")) {
        let items = list(&card.0, "items")
            .iter()
            .filter(|item| failed(item, now));
        for item in items {
            let at = whole(item, "at").unwrap_or(0).unsigned_abs();
            for name in text(item, "output").lines().filter_map(named) {
                let tasks = all.entry(name).or_default();
                let last = tasks.entry(card.text("title")).or_insert((at, card));
                last.0 = last.0.max(at);
            }
        }
    }
    let shared = all.into_iter().filter(|(_, tasks)| tasks.len() >= TASKS);
    shared.map(seen).collect()
}
