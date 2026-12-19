use super::encode;
use json::Value;
use sdk::workflow::{Span, Work};

fn span(workflow: &str, work: Work, start_ms: i64, end_ms: i64, failed: bool) -> Span {
    Span {
        trace: "t".to_string(),
        id: "s".to_string(),
        parent: String::new(),
        run: "run-1".to_string(),
        workflow: workflow.to_string(),
        version: 1,
        work,
        marks: Vec::new(),
        start_ms,
        end_ms,
        error: failed.then(|| "declined".to_string()),
    }
}

fn step(node: &str) -> Work {
    Work::Step {
        node: node.to_string(),
        visit: 1,
        attempt: 1,
        key: "k".to_string(),
        outcome: "completed".to_string(),
    }
}

fn run(outcome: &str) -> Work {
    Work::Run {
        call: "start".to_string(),
        outcome: outcome.to_string(),
    }
}

fn metrics(spans: &[Span]) -> Vec<Value> {
    let body = encode(spans, &[]).unwrap();
    let resource = &body.get("resourceMetrics").unwrap().as_array().unwrap()[0];
    let scope = &resource.get("scopeMetrics").unwrap().as_array().unwrap()[0];
    scope.get("metrics").unwrap().as_array().unwrap().to_vec()
}

fn named<'a>(metrics: &'a [Value], name: &str) -> &'a Value {
    let found = metrics
        .iter()
        .find(|metric| metric.get("name").and_then(Value::as_str) == Some(name));
    found.unwrap()
}

fn points(metric: &Value) -> Vec<(Vec<String>, String)> {
    let sum = metric.get("sum").unwrap();
    let each = |point: &Value| {
        let attributes = point.get("attributes").unwrap().as_array().unwrap();
        let said = |attribute: &Value| {
            let value = attribute.get("value").unwrap().get("stringValue").unwrap();
            value.as_str().unwrap().to_string()
        };
        let value = point.get("asInt").and_then(Value::as_str).unwrap();
        (attributes.iter().map(said).collect(), value.to_string())
    };
    sum.get("dataPoints")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(each)
        .collect()
}

fn point(labels: [&str; 2], value: &str) -> (Vec<String>, String) {
    (labels.map(String::from).to_vec(), value.to_string())
}

#[test]
fn step_attempts_add_up_by_workflow_and_node() {
    let spans = [
        span("orders", step("charge"), 1_000, 1_200, false),
        span("orders", step("charge"), 2_000, 2_050, true),
        span("orders", step("ship"), 3_000, 3_010, false),
        span("refunds", step("charge"), 500, 507, false),
    ];
    let metrics = metrics(&spans);
    assert_eq!(
        points(named(&metrics, "workflow.step.count")),
        [
            point(["orders", "charge"], "2"),
            point(["orders", "ship"], "1"),
            point(["refunds", "charge"], "1"),
        ]
    );
    assert_eq!(
        points(named(&metrics, "workflow.step.failures")),
        [
            point(["orders", "charge"], "1"),
            point(["orders", "ship"], "0"),
            point(["refunds", "charge"], "0"),
        ]
    );
    assert_eq!(
        points(named(&metrics, "workflow.step.duration")),
        [
            point(["orders", "charge"], "250"),
            point(["orders", "ship"], "10"),
            point(["refunds", "charge"], "7"),
        ]
    );
    assert!(
        metrics
            .iter()
            .all(|metric| metric.get("name").and_then(Value::as_str) != Some("workflow.run.count"))
    );
}

#[test]
fn every_metric_is_a_monotonic_delta_sum_over_the_window_of_its_spans() {
    let spans = [
        span("orders", step("charge"), 1_000, 1_200, false),
        span("orders", run("completed"), 900, 3_000, false),
    ];
    for metric in metrics(&spans) {
        let sum = metric.get("sum").unwrap();
        assert_eq!(sum.get("aggregationTemporality"), Some(&Value::Number(1.0)));
        assert_eq!(sum.get("isMonotonic"), Some(&Value::Bool(true)));
        let first = &sum.get("dataPoints").unwrap().as_array().unwrap()[0];
        let start = first.get("startTimeUnixNano").and_then(Value::as_str);
        let end = first.get("timeUnixNano").and_then(Value::as_str);
        assert_eq!((start, end), (Some("900000000"), Some("3000000000")));
    }
    let duration = named(&metrics(&spans), "workflow.step.duration").clone();
    assert_eq!(duration.get("unit").and_then(Value::as_str), Some("ms"));
}

#[test]
fn calls_on_runs_are_counted_by_outcome() {
    let spans = [
        span("orders", run("completed"), 1, 2, false),
        span("orders", run("parked"), 1, 2, false),
        span("orders", run("completed"), 1, 2, false),
        span("orders", run("failed"), 1, 2, true),
    ];
    let metrics = metrics(&spans);
    assert_eq!(metrics.len(), 1);
    assert_eq!(
        points(named(&metrics, "workflow.run.count")),
        [
            point(["orders", "completed"], "2"),
            point(["orders", "failed"], "1"),
            point(["orders", "parked"], "1"),
        ]
    );
}

#[test]
fn a_step_that_ends_before_it_starts_adds_no_time_and_custom_spans_add_nothing() {
    let custom = Work::Custom {
        name: "rate".to_string(),
        attributes: Vec::new(),
    };
    assert!(encode(&[span("orders", custom, 1, 2, false)], &[]).is_none());
    let backwards = [span("orders", step("charge"), 5_000, 4_000, false)];
    let metrics = metrics(&backwards);
    assert_eq!(
        points(named(&metrics, "workflow.step.duration")),
        [point(["orders", "charge"], "0")]
    );
}
