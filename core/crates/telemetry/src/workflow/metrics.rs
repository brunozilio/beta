use crate::workflow::otlp::{Envelope, nanos, object, string, text};
use json::Value;
use sdk::workflow::{Span, Work};
use std::collections::BTreeMap;

const DELTA: f64 = 1.0;

#[derive(Default)]
struct Tally {
    count: u64,
    failures: u64,
    millis: u64,
}

#[derive(Default)]
struct Totals<'a> {
    steps: BTreeMap<(&'a str, &'a str), Tally>,
    runs: BTreeMap<(&'a str, &'a str), u64>,
    start: Option<i64>,
    end: Option<i64>,
}

impl<'a> Totals<'a> {
    fn add(&mut self, span: &'a Span) {
        match &span.work {
            Work::Step { node, .. } => {
                let tally = self.steps.entry((&span.workflow, node)).or_default();
                tally.count += 1;
                tally.failures += u64::from(span.error.is_some());
                let took = span.end_ms.saturating_sub(span.start_ms).max(0);
                tally.millis = tally.millis.saturating_add(took.unsigned_abs());
            }
            Work::Run { outcome, .. } => {
                *self.runs.entry((&span.workflow, outcome)).or_default() += 1;
            }
            Work::Custom { .. } => return,
        }
        self.start = Some(self.start.map_or(span.start_ms, |at| at.min(span.start_ms)));
        self.end = Some(self.end.map_or(span.end_ms, |at| at.max(span.end_ms)));
    }

    fn point(&self, attributes: Vec<Value>, value: u64) -> Value {
        let start = self.start.unwrap_or_default();
        object(vec![
            ("attributes", Value::Array(attributes)),
            ("startTimeUnixNano", nanos(start)),
            ("timeUnixNano", nanos(self.end.unwrap_or(start).max(start))),
            ("asInt", text(&value.to_string())),
        ])
    }

    fn steps(&self, value: fn(&Tally) -> u64) -> Vec<Value> {
        let each = |((workflow, node), tally): (&(&str, &str), &Tally)| {
            let attributes = vec![
                string("workflow.name", workflow),
                string("workflow.step.node", node),
            ];
            self.point(attributes, value(tally))
        };
        self.steps.iter().map(each).collect()
    }

    fn runs(&self) -> Vec<Value> {
        let each = |((workflow, outcome), count): (&(&str, &str), &u64)| {
            let attributes = vec![
                string("workflow.name", workflow),
                string("workflow.run.outcome", outcome),
            ];
            self.point(attributes, *count)
        };
        self.runs.iter().map(each).collect()
    }
}

fn sum(name: &str, unit: &str, description: &str, points: Vec<Value>) -> Value {
    let sum = object(vec![
        ("dataPoints", Value::Array(points)),
        ("aggregationTemporality", Value::Number(DELTA)),
        ("isMonotonic", Value::Bool(true)),
    ]);
    object(vec![
        ("name", text(name)),
        ("unit", text(unit)),
        ("description", text(description)),
        ("sum", sum),
    ])
}

fn measured(totals: &Totals) -> Vec<Value> {
    let mut metrics = Vec::new();
    if !totals.steps.is_empty() {
        metrics.push(sum(
            "workflow.step.count",
            "{attempt}",
            "Step attempts that ended",
            totals.steps(|tally| tally.count),
        ));
        metrics.push(sum(
            "workflow.step.failures",
            "{attempt}",
            "Step attempts that failed",
            totals.steps(|tally| tally.failures),
        ));
        metrics.push(sum(
            "workflow.step.duration",
            "ms",
            "Time spent in step attempts; divide by workflow.step.count for the mean",
            totals.steps(|tally| tally.millis),
        ));
    }
    if !totals.runs.is_empty() {
        metrics.push(sum(
            "workflow.run.count",
            "{call}",
            "Calls that advanced a run, by the outcome they ended with",
            totals.runs(),
        ));
    }
    metrics
}

pub(crate) fn encode(spans: &[Span], resource: &[(String, String)]) -> Option<Value> {
    let mut totals = Totals::default();
    spans.iter().for_each(|span| totals.add(span));
    let metrics = measured(&totals);
    if metrics.is_empty() {
        return None;
    }
    let envelope = Envelope {
        resource,
        outer: "resourceMetrics",
        inner: "scopeMetrics",
        items: "metrics",
    };
    Some(envelope.wrap(metrics))
}

#[cfg(test)]
mod tests;
