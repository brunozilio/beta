use super::{BATCH, Exporter, KEPT, Telemetry};
use sdk::workflow::{Span, Tracer, Work};
use testkit::workflow::ScriptedHttp;

fn telemetry() -> Telemetry {
    Telemetry {
        endpoint: "http://localhost:4318".to_string(),
        headers: vec![("dd-api-key".to_string(), "s3cret".to_string())],
        attributes: vec![("team".to_string(), "payments".to_string())],
    }
}

fn step() -> Span {
    Span {
        trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
        id: "00f067aa0ba902b7".to_string(),
        parent: String::new(),
        run: "run-1".to_string(),
        workflow: "orders".to_string(),
        version: 1,
        work: Work::Step {
            node: "charge".to_string(),
            visit: 1,
            attempt: 1,
            key: "k".to_string(),
            outcome: "completed".to_string(),
        },
        marks: Vec::new(),
        start_ms: 1,
        end_ms: 2,
        error: None,
    }
}

fn custom() -> Span {
    let mut span = step();
    span.work = Work::Custom {
        name: "rate".to_string(),
        attributes: Vec::new(),
    };
    span
}

#[test]
fn spans_are_kept_until_the_export_posts_traces_then_metrics_once() {
    let http = ScriptedHttp::new();
    http.says(200, "{}", &[]);
    http.says(200, "{}", &[]);
    let exporter = Exporter::new(telemetry(), &http);
    exporter.record(step());
    exporter.record(step());
    assert!(http.calls().is_empty());
    assert_eq!(exporter.export(), Ok(()));
    assert_eq!(exporter.export(), Ok(()));
    let calls = http.calls();
    assert_eq!(calls.len(), 2);
    let (url, headers, body) = &calls[0];
    assert_eq!(url, "http://localhost:4318/v1/traces");
    assert!(headers.contains(&("content-type".to_string(), "application/json".to_string())));
    assert!(headers.contains(&("dd-api-key".to_string(), "s3cret".to_string())));
    assert_eq!(body.matches("step charge").count(), 2);
    assert!(body.contains("payments"));
    let (url, headers, body) = &calls[1];
    assert_eq!(url, "http://localhost:4318/v1/metrics");
    assert!(headers.contains(&("dd-api-key".to_string(), "s3cret".to_string())));
    assert!(body.contains("workflow.step.count"));
    assert!(body.contains("payments"));
}

#[test]
fn spans_with_nothing_to_measure_post_no_metrics() {
    let http = ScriptedHttp::new();
    http.says(200, "{}", &[]);
    let exporter = Exporter::new(telemetry(), &http);
    exporter.record(custom());
    assert_eq!(exporter.export(), Ok(()));
    assert_eq!(http.calls().len(), 1);
}

#[test]
fn a_failed_export_says_so_once_and_drops_what_it_could_not_send() {
    let http = ScriptedHttp::new();
    http.says(503, "busy", &[]);
    let exporter = Exporter::new(telemetry(), &http);
    exporter.record(step());
    let refused = exporter.export().unwrap_err();
    assert!(refused.contains("answered 503 to /v1/traces"), "{refused}");
    assert_eq!(http.calls().len(), 1);
    assert_eq!(exporter.export(), Ok(()));
    assert_eq!(http.calls().len(), 1);
}

#[test]
fn an_unreachable_collector_never_shows_a_header_value() {
    let http = ScriptedHttp::new();
    http.fails("could not connect with dd-api-key: s3cret");
    let exporter = Exporter::new(telemetry(), &http);
    exporter.record(step());
    let unreachable = exporter.export().unwrap_err();
    assert!(
        unreachable.starts_with("Telemetry was not sent"),
        "{unreachable}"
    );
    assert!(unreachable.contains("[hidden]"), "{unreachable}");
    assert!(!unreachable.contains("s3cret"), "{unreachable}");
}

#[test]
fn many_spans_are_posted_in_bounded_batches() {
    let http = ScriptedHttp::new();
    for _ in 0..4 {
        http.says(200, "{}", &[]);
    }
    let exporter = Exporter::new(telemetry(), &http);
    for _ in 0..BATCH * 2 + 1 {
        exporter.record(step());
    }
    assert_eq!(exporter.export(), Ok(()));
    let calls = http.calls();
    let traces: Vec<usize> = calls[..3]
        .iter()
        .map(|(_, _, body)| body.matches("step charge").count())
        .collect();
    assert_eq!(traces, [BATCH, BATCH, 1]);
    assert!(calls[3].0.ends_with("/v1/metrics"));
    assert!(
        calls[3]
            .2
            .contains(&format!("\"asInt\":\"{}\"", BATCH * 2 + 1))
    );
}

#[test]
fn spans_past_the_bound_are_left_out_and_reported() {
    let http = ScriptedHttp::new();
    for _ in 0..KEPT / BATCH + 1 {
        http.says(200, "{}", &[]);
    }
    let exporter = Exporter::new(telemetry(), &http);
    for _ in 0..KEPT + 3 {
        exporter.record(custom());
    }
    let left = exporter.export().unwrap_err();
    assert!(left.contains("left out 3 spans"), "{left}");
    assert_eq!(http.calls().len(), KEPT / BATCH);
    assert_eq!(exporter.export(), Ok(()));
}
