use crate::codec::{object, string, text};
use json::Value;
use sdk::Usage;

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub part: String,
    pub model: String,
    pub at: i64,
    pub usage: Usage,
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spent {
    pub part: String,
    pub calls: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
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

impl Spent {
    fn add(&mut self, call: &Call) {
        let usage = &call.usage;
        self.calls += 1;
        self.input += usage.input.unwrap_or(0);
        self.output += usage.output.unwrap_or(0);
        self.cache_read += usage.cache_read.unwrap_or(0);
        self.cache_write += usage.cache_write.unwrap_or(0);
        self.cached |= usage.cache_read.is_some() || usage.cache_write.is_some();
        self.credits = plus(self.credits, usage.credits);
        self.cost = plus(self.cost, call.cost);
    }

    pub fn prompt(&self) -> u64 {
        self.input + self.cache_read + self.cache_write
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

    pub fn total(&self) -> Spent {
        let mut total = Spent::default();
        self.calls.iter().for_each(|call| total.add(call));
        total
    }

    pub fn parts(&self) -> Vec<Spent> {
        let mut parts: Vec<Spent> = Vec::new();
        for call in &self.calls {
            match parts.iter_mut().find(|spent| spent.part == call.part) {
                Some(spent) => spent.add(call),
                None => {
                    let mut spent = Spent {
                        part: call.part.clone(),
                        ..Spent::default()
                    };
                    spent.add(call);
                    parts.push(spent);
                }
            }
        }
        parts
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
        usage: Usage {
            input: whole("input"),
            output: whole("output"),
            cache_read: whole("cache_read"),
            cache_write: whole("cache_write"),
            credits: real("credits"),
            ..Usage::default()
        },
        cost: real("cost"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Call, Spend, call_from, call_json};
    use sdk::Usage;

    fn call(part: &str, usage: Usage, cost: Option<f64>) -> Call {
        Call {
            part: part.to_string(),
            model: "claude:claude-opus-5-5".to_string(),
            at: 1_700_000_000_000,
            usage,
            cost,
        }
    }

    fn tokens(input: u64, output: u64, read: Option<u64>) -> Usage {
        Usage {
            input: Some(input),
            output: Some(output),
            cache_read: read,
            cache_write: read.map(|_| 0),
            ..Usage::default()
        }
    }

    #[test]
    fn usage_adds_up_by_part_in_the_order_the_parts_first_spent() {
        let mut spend = Spend::default();
        spend.record(call("main", tokens(100, 10, Some(300)), Some(0.5)));
        spend.record(call("explore-1", tokens(50, 5, Some(0)), Some(0.25)));
        spend.record(call("main", tokens(100, 20, Some(700)), Some(0.25)));
        spend.record(call("title", tokens(10, 1, None), None));
        let parts = spend.parts();
        let named: Vec<&str> = parts.iter().map(|spent| spent.part.as_str()).collect();
        assert_eq!(named, vec!["main", "explore-1", "title"]);
        let main = &parts[0];
        assert_eq!((main.calls, main.input, main.output), (2, 200, 30));
        assert_eq!(
            (main.cache_read, main.hit_rate()),
            (1000, Some(1000.0 / 1200.0))
        );
        assert_eq!(main.cost, Some(0.75));
        assert_eq!((parts[2].hit_rate(), parts[2].cost), (None, None));
        let total = spend.total();
        assert_eq!((total.calls, total.prompt(), total.output), (4, 1260, 36));
        assert_eq!((total.cost, total.credits), (Some(1.0), None));
    }

    #[test]
    fn credits_add_up_when_the_provider_meters_them() {
        let metered = |credits| Usage {
            credits: Some(credits),
            ..tokens(10, 1, None)
        };
        let spend = Spend::new(vec![
            call("main", metered(0.5), None),
            call("suggestion", metered(0.125), None),
        ]);
        assert_eq!(spend.total().credits, Some(0.625));
        assert_eq!(spend.total().hit_rate(), None);
    }

    #[test]
    fn a_recorded_call_reads_back_as_it_was_written() {
        let mut usage = tokens(1200, 80, Some(4000));
        usage.credits = Some(0.0123);
        let written = call("explore-2", usage, Some(0.031));
        let line = call_json(&written).to_json();
        assert!(line.contains("\"part\":\"explore-2\""));
        assert_eq!(call_from(&json::parse(&line).unwrap()), written);
        let bare = call("main", Usage::default(), None);
        let line = call_json(&bare).to_json();
        assert!(!line.contains("input") && !line.contains("cost"));
        assert_eq!(call_from(&json::parse(&line).unwrap()), bare);
    }
}
