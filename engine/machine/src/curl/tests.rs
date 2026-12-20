use super::{Reading, exchange_config, failure, parse_head, said};
use sdk::ports::Head;

fn read(parts: &[&[u8]]) -> (u16, String) {
    let mut reading = Reading::default();
    let mut body = Vec::new();
    for part in parts {
        reading.feed(part, &mut |_: &Head, bytes: &[u8]| {
            body.extend_from_slice(bytes);
            true
        });
    }
    let status = reading.head.map_or(0, |head| head.status);
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[test]
fn a_proxy_tunnel_answer_in_any_case_is_skipped_and_the_service_answer_is_read() {
    for tunnel in [
        "HTTP/1.1 200 Connection Established",
        "HTTP/1.0 200 connection established",
    ] {
        let first = format!("{tunnel}\r\nProxy-Agent: corp\r\n\r\nHTTP/2 201\r\n");
        let (status, body) = read(&[
            first.as_bytes(),
            b"content-type: application/json\r\n\r\n{\"a\":1}",
        ]);
        assert_eq!((status, body.as_str()), (201, r#"{"a":1}"#), "{tunnel}");
    }
}

#[test]
fn a_service_answer_that_names_a_connection_established_in_a_header_is_read_as_the_answer() {
    let (status, body) = read(&[b"HTTP/1.1 200 OK\r\nx-state: Connection established\r\n\r\nbody"]);
    assert_eq!((status, body.as_str()), (200, "body"));
}

#[test]
fn reading_stops_when_no_head_ends_within_the_limit() {
    let mut reading = Reading::default();
    let mut fed = 0;
    let chunk = vec![b'x'; 16 * 1024];
    let mut going = reading.feed(
        b"HTTP/1.1 200 Connection established\r\n\r\n",
        &mut |_: &Head, _: &[u8]| true,
    );
    while going && fed < 2 * 1024 * 1024 {
        going = reading.feed(&chunk, &mut |_: &Head, _: &[u8]| true);
        fed += chunk.len();
    }
    assert!(!going && fed <= 512 * 1024, "{fed}");
    assert!(reading.head.is_none());
}

#[test]
fn curl_is_told_to_leave_the_proxy_answer_out() {
    let headers = Vec::new();
    let call = super::Call {
        method: "POST",
        url: "https://oidc.us-east-1.amazonaws.com/client/register",
        headers: &headers,
        body: Some("{}"),
        upload: None,
        seconds: None,
    };
    let config = exchange_config(&call).unwrap_or_default();
    assert!(config.contains("\nsuppress-connect-headers\n"), "{config}");
}

#[test]
fn what_curl_said_is_its_last_line_without_the_exit_prefix() {
    let stderr = b"\ncurl: (56) CONNECT tunnel failed, response 407\n";
    assert_eq!(
        said(stderr, "https://sonar.corp"),
        "CONNECT tunnel failed, response 407"
    );
}

#[test]
fn what_curl_said_never_repeats_the_address_asked_and_stays_short() {
    let url = "https://sonar.corp/api/users/current?token=x";
    let stderr = format!("curl: (3) URL rejected: {url} {}", "y".repeat(900));
    let found = said(stderr.as_bytes(), url);
    assert!(!found.contains("token=x"), "{found}");
    assert!(found.starts_with("URL rejected: the address"));
    assert_eq!(found.chars().count(), super::SAID_MOST);
}

#[test]
fn a_failure_names_curls_words_and_the_proxy_only_when_curl_said_something() {
    assert_eq!(
        failure(56, "CONNECT tunnel failed, response 407"),
        "the request failed: the connection dropped (curl exit 56: CONNECT tunnel failed, response 407); check the address, the proxy and your network"
    );
    assert_eq!(
        failure(56, ""),
        "the request failed: the connection dropped (curl exit 56); check the address and your network"
    );
}

fn config_of(url: &str, body: Option<&str>) -> Result<String, String> {
    let headers = Vec::new();
    exchange_config(&super::Call {
        method: "POST",
        url,
        headers: &headers,
        body,
        upload: None,
        seconds: None,
    })
}

#[test]
fn curl_is_told_to_take_brackets_and_braces_in_an_address_as_they_are() {
    let config = config_of("https://api.example/items?ids[]=1&filter={a,b}", None).unwrap();
    assert!(config.contains("\ngloboff\n"), "{config}");
}

#[test]
fn an_inline_body_that_curl_would_read_as_a_file_name_is_refused() {
    let refused = config_of("https://api.example/p", Some("@/Users/me/.ssh/id_rsa")).unwrap_err();
    assert!(refused.contains("file name"), "{refused}");
    assert!(config_of("https://api.example/p", Some("me@example.com")).is_ok());
}

#[test]
fn a_bare_line_feed_ends_a_header_line_so_no_value_carries_a_line_break() {
    let head = parse_head(
        b"HTTP/1.1 302 Found\r\nLocation: https://a.test/\nSet-Cookie: s=1\r\nX-Odd: a\rb\r\nContent-Type: text/plain",
    )
    .unwrap();
    assert_eq!(head.status, 302);
    let named: Vec<(&str, &str)> = head
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        named,
        vec![
            ("Location", "https://a.test/"),
            ("Set-Cookie", "s=1"),
            ("Content-Type", "text/plain"),
        ]
    );
    let real = parse_head(b"HTTP/2 200\r\ncontent-type: application/json\r\nx-a: b c\r\n").unwrap();
    assert_eq!(real.headers.len(), 2);
    assert_eq!(real.headers[1], ("x-a".to_string(), "b c".to_string()));
}
