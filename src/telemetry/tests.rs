use super::{Exporter, Telemetry};
use sdk::{Span, Tracer, Work};
use testkit::ScriptedHttp;

fn telemetry() -> Telemetry {
    Telemetry {
        endpoint: "http://localhost:4318".to_string(),
        headers: vec![("dd-api-key".to_string(), "s3cret".to_string())],
        attributes: vec![("team".to_string(), "payments".to_string())],
        content: false,
    }
}

fn tool() -> Span {
    Span {
        trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
        id: "00f067aa0ba902b7".to_string(),
        parent: String::new(),
        conversation: "0001-abc".to_string(),
        task: None,
        work: Work::Tool {
            name: "Read".to_string(),
            call: "toolu_1".to_string(),
        },
        content: None,
        start_ms: 1,
        end_ms: 2,
        error: None,
    }
}

#[test]
fn spans_are_kept_until_the_export_posts_them_once_as_json() {
    let http = ScriptedHttp::default();
    http.says(200, "{}", &[]);
    let exporter = Exporter::new(telemetry(), &http);
    exporter.record(tool());
    exporter.record(tool());
    assert!(http.calls.lock().unwrap().is_empty());
    assert_eq!(exporter.export(), Ok(()));
    assert_eq!(exporter.export(), Ok(()));
    let calls = http.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    let (url, headers, body) = &calls[0];
    assert_eq!(url, "http://localhost:4318/v1/traces");
    assert!(headers.contains(&("content-type".to_string(), "application/json".to_string())));
    assert!(headers.contains(&("dd-api-key".to_string(), "s3cret".to_string())));
    assert_eq!(body.matches("execute_tool Read").count(), 2);
    assert!(body.contains("payments"));
}

#[test]
fn a_failed_export_says_so_and_drops_the_spans_it_could_not_send() {
    let http = ScriptedHttp::default();
    http.says(503, "busy", &[]);
    let exporter = Exporter::new(telemetry(), &http);
    exporter.record(tool());
    assert!(exporter.export().unwrap_err().contains("answered 503"));
    exporter.record(tool());
    let unreachable = exporter.export().unwrap_err();
    assert!(
        unreachable.starts_with("Telemetry was not sent"),
        "{unreachable}"
    );
    assert!(!unreachable.contains("s3cret"));
    assert_eq!(http.calls.lock().unwrap().len(), 2);
}
