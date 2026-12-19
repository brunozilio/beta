use crate::Usage;
use json::Value;

fn object(fields: Vec<(&str, Value)>) -> Value {
    let named = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(named).collect())
}

fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub part: String,
    pub model: String,
    pub at: i64,
    pub took: u64,
    pub usage: Usage,
    pub cost: Option<f64>,
    pub task: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spent {
    pub part: String,
    pub calls: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub peak: u64,
    pub took: u64,
    pub cached: bool,
    pub credits: Option<f64>,
    pub cost: Option<f64>,
}

fn plus(sum: Option<f64>, more: Option<f64>) -> Option<f64> {
    match (sum, more) {
        (None, None) => None,
        _ => Some(sum.unwrap_or(0.0) + more.unwrap_or(0.0)),
    }
}

fn sent(usage: &Usage) -> u64 {
    let parts = [usage.input, usage.cache_read, usage.cache_write];
    let sum = |sum: u64, each: &Option<u64>| sum.saturating_add(each.unwrap_or(0));
    parts.iter().fold(0, sum)
}

impl Spent {
    fn add(&mut self, call: &Call) {
        let usage = &call.usage;
        let more = |sum: u64, count: Option<u64>| sum.saturating_add(count.unwrap_or(0));
        self.calls = self.calls.saturating_add(1);
        self.input = more(self.input, usage.input);
        self.output = more(self.output, usage.output);
        self.cache_read = more(self.cache_read, usage.cache_read);
        self.cache_write = more(self.cache_write, usage.cache_write);
        self.peak = self.peak.max(sent(usage));
        self.took = self.took.saturating_add(call.took);
        self.cached |= usage.cache_read.is_some() || usage.cache_write.is_some();
        self.credits = plus(self.credits, usage.credits);
        self.cost = plus(self.cost, call.cost);
    }

    pub fn prompt(&self) -> u64 {
        self.input
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write)
    }

    pub fn hit_rate(&self) -> Option<f64> {
        let prompt = self.prompt();
        (self.cached && prompt > 0).then(|| self.cache_read as f64 / prompt as f64)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spend {
    calls: Vec<Call>,
}

impl Spend {
    pub fn new(calls: Vec<Call>) -> Self {
        Spend { calls }
    }

    pub fn record(&mut self, call: Call) {
        self.calls.push(call);
    }

    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    pub fn total(&self) -> Spent {
        self.since(0)
    }

    pub fn count(&self) -> usize {
        self.calls.len()
    }

    pub fn since(&self, from: usize) -> Spent {
        let mut total = Spent::default();
        let calls = self.calls.iter().skip(from);
        calls.for_each(|call| total.add(call));
        total
    }

    pub fn between(&self, from_ms: i64, to_ms: i64) -> Spent {
        let mut total = Spent::default();
        let inside = self
            .calls
            .iter()
            .filter(|call| (from_ms..=to_ms).contains(&call.at));
        inside.for_each(|call| total.add(call));
        total
    }

    pub fn context(&self, part: &str) -> u64 {
        let last = self.calls.iter().rev().find(|call| call.part == part);
        last.map_or(0, |call| sent(&call.usage))
    }

    pub fn made(&self, from: usize, part: &str) -> Vec<&Call> {
        let calls = self.calls.iter().skip(from);
        calls.filter(|call| call.part == part).collect()
    }

    pub fn parts(&self) -> Vec<Spent> {
        self.by(|call| Some(call.part.as_str()))
    }

    pub fn models(&self) -> Vec<Spent> {
        self.by(|call| Some(call.model.as_str()))
    }

    pub fn tasks(&self) -> Vec<Spent> {
        self.by(|call| call.task.as_deref())
    }

    fn by(&self, key: impl Fn(&Call) -> Option<&str>) -> Vec<Spent> {
        let mut groups: Vec<Spent> = Vec::new();
        for call in &self.calls {
            let Some(name) = key(call) else {
                continue;
            };
            match groups.iter_mut().find(|spent| spent.part == name) {
                Some(spent) => spent.add(call),
                None => {
                    let mut spent = Spent {
                        part: name.to_string(),
                        ..Spent::default()
                    };
                    spent.add(call);
                    groups.push(spent);
                }
            }
        }
        groups
    }
}

fn whole(value: Option<u64>) -> Option<(&'static str, Value)> {
    value.map(|n| ("", Value::Number(n as f64)))
}

fn real(value: Option<f64>) -> Option<(&'static str, Value)> {
    value.map(|n| ("", Value::Number(n)))
}

pub fn call_json(call: &Call) -> Value {
    let usage = &call.usage;
    let mut fields = vec![
        ("part", string(&call.part)),
        ("model", string(&call.model)),
        ("at", Value::Number(call.at as f64)),
    ];
    if call.took > 0 {
        fields.push(("took", Value::Number(call.took as f64)));
    }
    fields.extend(call.task.as_deref().map(|task| ("task", string(task))));
    let measured = [
        ("input", whole(usage.input)),
        ("output", whole(usage.output)),
        ("cache_read", whole(usage.cache_read)),
        ("cache_write", whole(usage.cache_write)),
        ("credits", real(usage.credits)),
        ("cost", real(call.cost)),
    ];
    for (name, found) in measured {
        fields.extend(found.map(|(_, value)| (name, value)));
    }
    object(fields)
}

pub fn call_from(value: &Value) -> Call {
    let real = |key: &str| value.get(key).and_then(Value::as_f64);
    let whole = |key: &str| real(key).map(|n| n.max(0.0) as u64);
    Call {
        part: text(value, "part").to_string(),
        model: text(value, "model").to_string(),
        at: real("at").map_or(0, |n| n as i64),
        took: whole("took").unwrap_or(0),
        usage: Usage {
            input: whole("input"),
            output: whole("output"),
            cache_read: whole("cache_read"),
            cache_write: whole("cache_write"),
            credits: real("credits"),
            ..Usage::default()
        },
        cost: real("cost"),
        task: value
            .get("task")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

#[cfg(test)]
mod tests;
