use super::Hello;

fn attributes(params: &str) -> Vec<(String, String)> {
    let params = json::parse(params).unwrap();
    let hello = Hello::take(&params).unwrap();
    hello.telemetry.unwrap().attributes
}

const TELEMETRY: &str = "\"telemetry\":{\"endpoint\":\"http://localhost:4318\"";

#[test]
fn the_client_named_in_hello_marks_the_resource_of_every_span_exported() {
    let said = attributes(&format!(
        "{{\"protocol\":2,\"client\":{{\"name\":\"desk\",\"version\":\"2.1.0\"}},{TELEMETRY}}}}}"
    ));
    assert_eq!(
        said,
        [
            (telemetry::client_attribute("name"), "desk".to_string()),
            (telemetry::client_attribute("version"), "2.1.0".to_string()),
        ]
    );
}

#[test]
fn an_attribute_the_channel_sets_itself_wins_over_the_client() {
    let name = telemetry::client_attribute("name");
    let said = attributes(&format!(
        "{{\"protocol\":2,\"client\":{{\"name\":\"desk\"}},{TELEMETRY},\"attributes\":{{\"{name}\":\"mine\"}}}}}}"
    ));
    assert_eq!(said, [(name, "mine".to_string())]);
}

#[test]
fn a_client_that_is_not_an_object_of_texts_is_refused() {
    let params = json::parse(&format!(
        "{{\"protocol\":2,\"client\":{{\"name\":7}},{TELEMETRY}}}}}"
    ))
    .unwrap();
    let refused = Hello::take(&params).unwrap_err();
    assert!(refused.starts_with("client:"), "{refused}");
}

#[test]
fn without_telemetry_the_client_changes_nothing() {
    let params = json::parse("{\"protocol\":2,\"client\":{\"name\":\"desk\"}}").unwrap();
    assert_eq!(Hello::take(&params).unwrap().telemetry, None);
}

#[test]
fn a_header_value_is_sent_as_given_even_when_it_starts_with_a_dollar() {
    let params = json::parse(
        "{\"protocol\":2,\"telemetry\":{\"endpoint\":\"https://otel.corp\",\"headers\":{\"k\":\"$KEY\"}}}",
    )
    .unwrap();
    let kept = Hello::take(&params).unwrap().telemetry.unwrap();
    assert_eq!(kept.headers, [("k".to_string(), "$KEY".to_string())]);
}

#[test]
fn an_endpoint_whose_host_only_starts_like_this_machine_or_a_header_that_is_no_text_is_refused() {
    for endpoint in ["http://localhost.evil.com", "http://127.0.0.1@evil.com"] {
        let params = json::parse(&format!(
            "{{\"protocol\":2,\"telemetry\":{{\"endpoint\":\"{endpoint}\"}}}}"
        ))
        .unwrap();
        assert!(Hello::take(&params).unwrap_err().contains("use https://"));
    }
    let params = json::parse(
        "{\"protocol\":2,\"telemetry\":{\"endpoint\":\"https://otel.corp\",\"headers\":{\"k\":3}}}",
    )
    .unwrap();
    assert!(
        Hello::take(&params)
            .unwrap_err()
            .contains("telemetry.headers.k")
    );
}
