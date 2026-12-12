use crate::codec::{object, string, text};
use json::Value;
use sdk::Usage;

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

impl Spent {
    fn add(&mut self, call: &Call) {
        let usage = &call.usage;
        self.calls += 1;
        self.input += usage.input.unwrap_or(0);
        self.output += usage.output.unwrap_or(0);
        self.cache_read += usage.cache_read.unwrap_or(0);
        self.cache_write += usage.cache_write.unwrap_or(0);
        let sent = [usage.input, usage.cache_read, usage.cache_write];
        self.peak = self
            .peak
            .max(sent.iter().map(|each| each.unwrap_or(0)).sum());
        self.took += call.took;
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

    pub(crate) fn between(&self, from_ms: i64, to_ms: i64) -> Spent {
        let mut total = Spent::default();
        let inside = self
            .calls
            .iter()
            .filter(|call| (from_ms..=to_ms).contains(&call.at));
        inside.for_each(|call| total.add(call));
        total
    }

    pub(crate) fn context(&self, part: &str) -> u64 {
        let last = self.calls.iter().rev().find(|call| call.part == part);
        last.map_or(0, |call| {
            let usage = &call.usage;
            let sent = [usage.input, usage.cache_read, usage.cache_write];
            sent.iter().map(|each| each.unwrap_or(0)).sum()
        })
    }

    pub(crate) fn made(&self, from: usize, part: &str) -> Vec<&Call> {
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
mod tests {
    use super::{Call, Spend, Spent, call_from, call_json};
    use sdk::Usage;

    fn call(part: &str, usage: Usage, cost: Option<f64>) -> Call {
        Call {
            part: part.to_string(),
            model: "claude:claude-opus-5-5".to_string(),
            at: 1_700_000_000_000,
            took: 0,
            usage,
            cost,
            task: None,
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
    fn the_context_is_what_the_last_call_of_the_part_sent() {
        let mut spend = Spend::default();
        assert_eq!(spend.context("main"), 0);
        spend.record(call("main", tokens(100, 10, Some(300)), None));
        spend.record(call("main", tokens(150, 20, Some(700)), None));
        spend.record(call("title", tokens(10, 1, None), None));
        assert_eq!(spend.context("main"), 850);
    }

    #[test]
    fn calls_count_by_model_in_the_order_each_model_first_answered() {
        let mut spend = Spend::default();
        spend.record(call("main", tokens(100, 10, None), None));
        let mut small = call("title", tokens(10, 1, None), None);
        small.model = "claude:claude-haiku-5".to_string();
        spend.record(small);
        spend.record(call("main", tokens(100, 20, None), None));
        let models = spend.models();
        let counted: Vec<(&str, u64)> = models
            .iter()
            .map(|spent| (spent.part.as_str(), spent.calls))
            .collect();
        assert_eq!(
            counted,
            vec![("claude:claude-opus-5-5", 2), ("claude:claude-haiku-5", 1)]
        );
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
    fn the_peak_is_the_largest_context_one_call_sent() {
        let spend = Spend::new(vec![
            call("main", tokens(100, 1, Some(300)), None),
            call("main", tokens(900, 1, None), None),
            call("main", tokens(200, 1, Some(500)), None),
        ]);
        assert_eq!(spend.total().peak, 900);
        assert_eq!(spend.total().prompt(), 2000);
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
        let tagged = Call {
            task: Some("ABC-1".to_string()),
            ..bare
        };
        let line = call_json(&tagged).to_json();
        assert!(line.contains("\"task\":\"ABC-1\""));
        assert_eq!(call_from(&json::parse(&line).unwrap()), tagged);
    }

    #[test]
    fn the_calls_after_a_mark_add_up_with_their_time() {
        let timed = |took: u64, output: u64| Call {
            took,
            ..call("main", tokens(100, output, None), Some(0.5))
        };
        let spend = Spend::new(vec![timed(900, 5), timed(1500, 40), timed(500, 10)]);
        assert_eq!(spend.count(), 3);
        let later = spend.since(1);
        assert_eq!((later.calls, later.output, later.took), (2, 50, 2000));
        assert_eq!(later.cost, Some(1.0));
        assert_eq!(spend.since(3), Spent::default());
        let line = call_json(&timed(1500, 40)).to_json();
        assert!(line.contains("\"took\":1500"));
        assert_eq!(call_from(&json::parse(&line).unwrap()).took, 1500);
    }

    #[test]
    fn usage_adds_up_by_task_leaving_out_the_calls_of_no_task() {
        let on = |task: Option<&str>, cost: f64| Call {
            task: task.map(str::to_string),
            ..call("main", tokens(10, 1, None), Some(cost))
        };
        let spend = Spend::new(vec![
            on(None, 0.5),
            on(Some("ABC-1"), 0.25),
            on(Some("ABC-2"), 1.0),
            on(Some("ABC-1"), 0.25),
        ]);
        let tasks = spend.tasks();
        let named: Vec<(&str, u64, Option<f64>)> = tasks
            .iter()
            .map(|spent| (spent.part.as_str(), spent.calls, spent.cost))
            .collect();
        assert_eq!(
            named,
            vec![("ABC-1", 2, Some(0.5)), ("ABC-2", 1, Some(1.0))]
        );
        assert_eq!(spend.total().cost, Some(2.0));
    }
}
