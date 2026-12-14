use super::Telemetry;

fn endpoint(given: &str) -> Result<String, String> {
    Telemetry::new(given, Vec::new(), Vec::new()).map(|kept| kept.endpoint)
}

#[test]
fn the_value_keeps_the_address_without_its_last_slash_and_the_headers_as_given() {
    let headers = vec![("dd-api-key".to_string(), "$DD_API_KEY".to_string())];
    let attributes = vec![("team".to_string(), "payments".to_string())];
    let kept = Telemetry::new(
        "http://localhost:4318/",
        headers.clone(),
        attributes.clone(),
    );
    let wanted = Telemetry {
        endpoint: "http://localhost:4318".to_string(),
        headers,
        attributes,
    };
    assert_eq!(kept, Ok(wanted));
}

#[test]
fn https_anywhere_and_plain_http_to_this_machine_are_taken() {
    for given in [
        "https://otel.corp",
        "https://otel.corp:4318/v1",
        "http://localhost",
        "http://localhost:4318",
        "http://127.0.0.1:4318/",
        "http://[::1]:4318",
        "HTTP://LOCALHOST:4318",
    ] {
        assert!(endpoint(given).is_ok(), "{given} was refused");
    }
}

#[test]
fn plain_http_whose_host_only_looks_local_is_refused() {
    for given in [
        "http://collector.corp:4318",
        "http://localhost.evil.com",
        "http://localhost.evil.com:4318",
        "http://127.0.0.1@evil.com",
        "http://localhost:4318@evil.com",
        "http://127.0.0.1.evil.com",
        "http://localhost:evil",
        "http://[::1].evil.com",
        "https://user@",
        "https://",
        "ftp://localhost",
        "",
    ] {
        let refused = endpoint(given).unwrap_err();
        assert!(refused.contains("use https://"), "{given}: {refused}");
    }
}
