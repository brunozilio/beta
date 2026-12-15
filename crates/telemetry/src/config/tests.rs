use super::Telemetry;

fn endpoint(given: &str) -> Result<String, String> {
    Telemetry::new(given, Vec::new(), Vec::new()).map(|kept| kept.endpoint)
}

fn headed(name: &str, value: &str) -> Result<Telemetry, String> {
    let headers = vec![(name.to_string(), value.to_string())];
    Telemetry::new("https://otel.corp", headers, Vec::new())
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
        "https://[2001:db8::1]:4318",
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
        "http://localhost@evil.com",
        "http://evil.com#@localhost",
        "http://evil.com?@localhost",
        "http://localhost\\@evil.com",
        "http://127.0.0.1.evil.com",
        "http://localhost:evil",
        "http://[::1].evil.com",
        "http://[::1]evil",
        "http://local host",
        "http://localhost\n.evil.com",
    ] {
        let refused = endpoint(given).unwrap_err();
        assert!(refused.contains("use https://"), "{given}: {refused}");
    }
}

#[test]
fn an_address_with_a_user_a_query_or_no_host_is_refused_without_echoing_it() {
    for given in [
        "https://user:s3cret@otel.corp",
        "https://otel.corp/?token=s3cret",
        "https://otel.corp/#s3cret",
        "https://user@",
        "https://",
        "https://:4318",
        "ftp://localhost",
        "",
    ] {
        let refused = endpoint(given).unwrap_err();
        assert!(refused.contains("use https://"), "{given}: {refused}");
        assert!(!refused.contains("s3cret"), "{refused}");
    }
}

#[test]
fn a_header_that_could_split_the_request_is_refused_without_its_value() {
    let broken = headed("authorization", "Bearer s3cret\r\nx-evil: 1").unwrap_err();
    assert!(broken.contains("authorization"), "{broken}");
    assert!(!broken.contains("s3cret"), "{broken}");
    let named = headed("x evil:", "s3cret").unwrap_err();
    assert!(named.contains("a name is letters"), "{named}");
    assert!(!named.contains("s3cret"), "{named}");
    assert!(headed("", "value").is_err());
    assert!(headed("x-api-key", "a\tb c=d").is_ok());
}
