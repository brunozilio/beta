use crate::value::{list, text, whole};
use json::Value;
use std::collections::HashMap;

const RECORD: &str = "record";
const PLACE: &str = "place";
const PROMPT: [&str; 3] = ["input", "cache_read", "cache_write"];
const SLOT: i64 = 15 * 60 * 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum From {
    Own,
    Server,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Key {
    pub at: i64,
    pub model: String,
    pub from: From,
    pub by: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sum {
    pub calls: u64,
    pub unpriced: u64,
    pub tokens: f64,
    pub cost: Option<f64>,
    pub credits: Option<f64>,
}

fn plus(one: Option<f64>, other: Option<f64>) -> Option<f64> {
    match (one, other) {
        (None, None) => None,
        _ => Some(one.unwrap_or(0.0) + other.unwrap_or(0.0)),
    }
}

fn real(line: &Value, name: &str) -> Option<f64> {
    let found = line.get(name).and_then(Value::as_f64);
    found.filter(|found| found.is_finite() && *found >= 0.0)
}

impl Sum {
    pub fn add(&mut self, more: &Sum) {
        self.calls += more.calls;
        self.unpriced += more.unpriced;
        self.tokens += more.tokens;
        self.cost = plus(self.cost, more.cost);
        self.credits = plus(self.credits, more.credits);
    }

    fn of(line: &Value) -> Sum {
        let count = |name: &str| real(line, name).unwrap_or(0.0);
        let cost = real(line, "cost");
        Sum {
            calls: 1,
            unpriced: u64::from(cost.is_none()),
            tokens: PROMPT.map(count).iter().sum::<f64>() + count("output"),
            cost,
            credits: real(line, "credits"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub root: String,
    pub used: HashMap<Key, Sum>,
}

fn slot(at: i64) -> i64 {
    at - at.rem_euclid(SLOT)
}

impl Session {
    pub fn take(&mut self, line: &str) {
        let Ok(line) = json::parse(line) else {
            return;
        };
        match text(&line, RECORD) {
            "" => self.called(&line),
            PLACE => self.root = text(&line, "root").to_string(),
            _ => {}
        }
    }

    fn called(&mut self, line: &Value) {
        let Some(at) = whole(line, "at").filter(|at| *at > 0) else {
            return;
        };
        let key = Key {
            at: slot(at),
            model: text(line, "model").to_string(),
            from: match text(line, "from") {
                "own" => From::Own,
                "server" => From::Server,
                _ => From::Unknown,
            },
            by: text(line, "by").to_string(),
        };
        self.used.entry(key).or_default().add(&Sum::of(line));
    }

    pub fn told(kept: &Value) -> Option<Session> {
        let began = text(kept, "id").split('-').next()?;
        let at = began.parse::<i64>().ok().filter(|at| *at > 0)?;
        let key = Key {
            at: slot(at),
            ..Key::default()
        };
        let used = HashMap::from([(key, Sum::of(kept))]);
        Some(Session {
            root: String::new(),
            used,
        })
    }
}

pub fn sessions(card: &Value) -> &[Value] {
    let spent = card.get("spent").unwrap_or(&Value::Null);
    list(spent, "sessions")
}

#[cfg(test)]
mod tests;
