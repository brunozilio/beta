use crate::value::{list, text, whole};
use json::Value;
use std::collections::HashMap;

const RECORD: &str = "record";
const PLACE: &str = "place";
const HELPER: &str = "helper";
const MAIN: &str = "main";
const COMPACT: &str = "compact";
const PROMPT: [&str; 3] = ["input", "cache_read", "cache_write"];
const SLOT: i64 = 15 * 60 * 1000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Key {
    pub at: i64,
    pub model: String,
    pub by: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Helped {
    pub calls: u64,
    pub errors: u64,
    pub blocked: u64,
    pub reads: u64,
    pub writes: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Used {
    pub steps: u64,
    pub compactions: u64,
    pub prompt: f64,
    pub cacheable: f64,
    pub cached: f64,
    pub output: f64,
    pub said: f64,
    pub helped: Helped,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sum {
    pub calls: u64,
    pub unpriced: u64,
    pub tokens: f64,
    pub cost: Option<f64>,
    pub credits: Option<f64>,
    pub used: Used,
}

impl Used {
    fn of(line: &Value) -> Used {
        let count = |name: &str| real(line, name).unwrap_or(0.0);
        let prompt = PROMPT.map(count).iter().sum();
        let caches = real(line, "cache_read").is_some();
        let main = text(line, "part") == MAIN;
        Used {
            steps: u64::from(main),
            prompt,
            cacheable: if caches { prompt } else { 0.0 },
            cached: count("cache_read"),
            output: count("output"),
            said: if main { count("output") } else { 0.0 },
            ..Used::default()
        }
    }

    pub fn add(&mut self, more: &Used, own: bool) {
        self.compactions += more.compactions;
        self.prompt += more.prompt;
        self.cacheable += more.cacheable;
        self.cached += more.cached;
        self.output += more.output;
        if own {
            self.steps += more.steps;
            self.said += more.said;
        }
        let helped = &mut self.helped;
        helped.calls += more.helped.calls;
        helped.errors += more.helped.errors;
        helped.blocked += more.helped.blocked;
        helped.reads += more.helped.reads;
        helped.writes += more.helped.writes;
    }
}

impl Helped {
    fn of(line: &Value) -> Helped {
        let count = |name: &str| whole(line, name).unwrap_or(0).unsigned_abs();
        let blocked = list(line, "blocked").iter();
        let blocked = blocked.filter_map(|pair| pair.as_array()?.get(1)?.as_f64());
        Helped {
            calls: count("calls"),
            errors: count("errors"),
            blocked: blocked.map(|count| count.max(0.0) as u64).sum(),
            reads: count("memory_reads"),
            writes: count("memory_writes"),
        }
    }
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
        self.used.add(&more.used, true);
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
            used: Used::of(line),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub root: String,
    pub used: HashMap<Key, Sum>,
    pub aside: HashMap<i64, Used>,
    pub compacting: bool,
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
            HELPER => self.helped(&line),
            PLACE => self.root = text(&line, "root").to_string(),
            _ => {}
        }
    }

    fn helped(&mut self, line: &Value) {
        let Some(at) = whole(line, "at").filter(|at| *at > 0) else {
            return;
        };
        let used = Used {
            helped: Helped::of(line),
            ..Used::default()
        };
        let aside = self.aside.entry(slot(at)).or_default();
        aside.add(&used, true);
    }

    fn called(&mut self, line: &Value) {
        let Some(at) = whole(line, "at").filter(|at| *at > 0) else {
            return;
        };
        let key = Key {
            at: slot(at),
            model: text(line, "model").to_string(),
            by: text(line, "by").to_string(),
        };
        let compacts = text(line, "part") == COMPACT;
        let mut sum = Sum::of(line);
        sum.used.compactions = u64::from(compacts && !self.compacting);
        self.compacting = compacts;
        self.used.entry(key).or_default().add(&sum);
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
            used,
            ..Session::default()
        })
    }
}

pub fn sessions(card: &Value) -> &[Value] {
    let spent = card.get("spent").unwrap_or(&Value::Null);
    list(spent, "sessions")
}

#[cfg(test)]
mod tests;
