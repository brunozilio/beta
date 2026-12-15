use super::*;

fn exchange<'a>(headers: &'a Headers, body: &[u8]) -> Exchange<'a> {
    let mut exchange = Exchange::begin(
        "POST",
        "https://www.figma.com/api/session/app_auth",
        headers,
        22,
    );
    exchange.keeping = true;
    exchange.keep(body);
    exchange
}

fn head(status: u16) -> Head {
    Head {
        status,
        headers: vec![(
            "set-cookie".to_string(),
            "figma.session=BAh7; path=/".to_string(),
        )],
    }
}

#[test]
fn an_answered_exchange_is_one_line_with_its_status_and_time() {
    let headers = vec![("Cookie".to_string(), String::new())];
    let lines = exchange(&headers, br#"{"meta":{"id":"abc"}}"#).lines(&Ok(head(200)), false);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("POST https://www.figma.com/api/session/app_auth -> 200 in "));
}

#[test]
fn a_detailed_exchange_shows_headers_and_body_without_their_secrets() {
    let headers = vec![
        ("Accept".to_string(), "application/json".to_string()),
        ("Authorization".to_string(), "Bearer t".to_string()),
    ];
    let answer = br#"{"meta":{"id":"abc"},"access_token":"t1"}"#;
    let lines = exchange(&headers, answer).lines(&Ok(head(200)), true);
    assert_eq!(
        lines[1..],
        [
            "> Accept: application/json",
            "> Authorization: [hidden]",
            "> body: 22 bytes",
            "< set-cookie: figma.session=[hidden]; path=/",
            r#"< {"meta":{"id":"abc"},"access_token":"[hidden]"}"#,
        ]
    );
}

#[test]
fn a_refused_or_failed_exchange_shows_what_came_back_without_the_headers() {
    let headers = vec![("Authorization".to_string(), "Bearer t".to_string())];
    let lines = exchange(&headers, b"<html>blocked</html>").lines(&Ok(head(403)), false);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("-> 403 in "));
    assert_eq!(lines[1], "< <html>blocked</html>");
    let failed = exchange(&headers, b"").lines(&Err("could not connect".to_string()), false);
    assert_eq!(failed.len(), 1);
    assert!(failed[0].ends_with("ms: could not connect"));
}

#[test]
fn a_long_body_keeps_its_start_and_says_how_much_came() {
    let headers = Vec::new();
    let long = vec![b'a'; KEPT + 10];
    let lines = exchange(&headers, &long).lines(&Ok(head(500)), false);
    assert_eq!(
        lines.last().unwrap(),
        &format!("< ... {KEPT} of {} bytes shown", KEPT + 10)
    );
}

#[test]
fn a_detailed_exchange_hides_an_unlisted_request_header_and_the_code_of_a_redirect() {
    let headers = vec![("x-honeycomb-team".to_string(), "hcaik_01".to_string())];
    let answered = Head {
        status: 302,
        headers: vec![(
            "Location".to_string(),
            "https://app.example/cb?code=abc123&state=s".to_string(),
        )],
    };
    let lines = exchange(&headers, b"").lines(&Ok(answered), true);
    assert_eq!(
        lines[1..],
        [
            "> x-honeycomb-team: [hidden]",
            "> body: 22 bytes",
            "< Location: https://app.example/cb?code=[hidden]&state=s",
        ]
    );
}
