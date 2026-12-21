use super::{Log, Severity, any, line, pairs, plain, records};
use json::Value;

fn log(trace: &'static str, span: &'static str) -> Log<'static> {
    Log {
        at_ms: 1_700_000_000_123,
        severity: Severity::Warn,
        event: "beta.audit.api_activity",
        body: json::parse(r#"{"class_uid":6003,"time":1700000000123,"actor":{"user":{"name":"Ana"}},"ok":true,"ratio":0.5,"none":null,"list":["a",2]}"#).unwrap(),
        attributes: vec![
            ("user.id", Value::String("ana".to_string())),
            ("user.roles", json::parse(r#"["admin"]"#).unwrap()),
        ],
        trace,
        span,
    }
}

#[test]
fn a_log_line_is_an_otlp_export_with_the_resource_the_spans_have() {
    let written = line(
        &log("", ""),
        &[("deployment.environment".to_string(), "prod".to_string())],
    );
    let resource = &written.get("resourceLogs").unwrap().as_array().unwrap()[0];
    let attributes = resource.get("resource").unwrap().get("attributes").unwrap();
    let keys: Vec<&str> = attributes
        .as_array()
        .unwrap()
        .iter()
        .map(|each| each.get("key").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        ["service.name", "service.version", "deployment.environment"]
    );
    let found = records(&written);
    assert_eq!(found.len(), 1);
    let record = found[0];
    assert_eq!(
        record.get("timeUnixNano").unwrap().as_str(),
        Some("1700000000123000000")
    );
    assert_eq!(
        record.get("observedTimeUnixNano").unwrap().as_str(),
        Some("1700000000123000000")
    );
    assert_eq!(record.get("severityNumber").unwrap().as_f64(), Some(13.0));
    assert_eq!(record.get("severityText").unwrap().as_str(), Some("WARN"));
    assert_eq!(
        record.get("eventName").unwrap().as_str(),
        Some("beta.audit.api_activity")
    );
    assert!(record.get("traceId").is_none() && record.get("spanId").is_none());
    let read = pairs(record.get("attributes").unwrap().as_array().unwrap());
    assert_eq!(
        read.to_json(),
        r#"{"user.id":"ana","user.roles":["admin"]}"#
    );
}

#[test]
fn a_body_goes_through_any_value_and_back_whole() {
    let given = log("", "").body;
    let encoded = any(&given);
    assert!(
        encoded
            .to_json()
            .contains(r#"{"key":"class_uid","value":{"intValue":"6003"}}"#)
    );
    assert!(encoded.to_json().contains(r#"{"doubleValue":0.5}"#));
    assert_eq!(plain(&encoded), given);
    assert_eq!(
        plain(&json::parse(r#"{"bytesValue":"AA=="}"#).unwrap()),
        Value::Null
    );
}

#[test]
fn only_a_valid_trace_and_span_are_kept() {
    let trace = "0af7651916cd43dd8448eb211c80319c";
    let kept = line(&log(trace, "b7ad6b7169203331"), &[]);
    let record = records(&kept)[0];
    assert_eq!(record.get("traceId").unwrap().as_str(), Some(trace));
    assert_eq!(
        record.get("spanId").unwrap().as_str(),
        Some("b7ad6b7169203331")
    );
    for (trace, span) in [
        ("00000000000000000000000000000000", "b7ad6b7169203331"),
        ("xyz", ""),
        (trace, "short"),
    ] {
        let written = line(&log(trace, span), &[]);
        let record = records(&written)[0];
        assert!(record.get("spanId").is_none(), "{trace} {span}");
    }
}
