use super::{loaded_names, plain_refusal, retry_after_ms, tools_in_conversation};
use sdk::Kind;

#[test]
fn tools_join_the_conversation_from_gpt_5_4_on() {
    assert!(tools_in_conversation("openai:gpt-5.4"));
    assert!(tools_in_conversation("gpt-5.6-sol"));
    assert!(tools_in_conversation("gpt-6"));
    assert!(!tools_in_conversation("gpt-5.3-codex"));
    assert!(!tools_in_conversation("gpt-5"));
    assert!(!tools_in_conversation("claude-opus-5"));
    assert!(!tools_in_conversation("gpt-x"));
}

#[test]
fn loaded_tool_names_come_from_the_search_answer() {
    let answer =
        "Loaded; call them from now on:\n[{\"name\":\"a\"},{\"name\":\"b\"}]\n\nNot loaded yet: c";
    assert_eq!(loaded_names(answer), vec!["a", "b"]);
    assert!(loaded_names("nothing").is_empty());
}

#[test]
fn a_plain_refusal_names_the_status_and_cuts_long_bodies() {
    assert_eq!(plain_refusal(502, "").message, "provider returned HTTP 502");
    assert_eq!(plain_refusal(429, "slow").kind, Kind::Overloaded);
    assert_eq!(plain_refusal(401, "x").kind, Kind::Unauthorized);
    assert_eq!(plain_refusal(403, "token expired").kind, Kind::Unauthorized);
    assert_eq!(
        plain_refusal(403, "not available in your region").kind,
        Kind::Provider
    );
    assert_eq!(plain_refusal(413, "x").kind, Kind::TooLong);
    assert_eq!(plain_refusal(400, "x").kind, Kind::Provider);
    assert_eq!(plain_refusal(400, &"a".repeat(400)).message.len(), 28 + 300);
}

#[test]
fn the_wait_the_server_asks_for_is_read_from_its_header() {
    let headers = vec![("Retry-After-Ms".to_string(), " 150 ".to_string())];
    assert_eq!(retry_after_ms(&headers), Some(150));
    assert_eq!(retry_after_ms(&[]), None);
    let pair = |name: &str, value: &str| (name.to_string(), value.to_string());
    assert_eq!(retry_after_ms(&[pair("Retry-After", " 20 ")]), Some(20_000));
    assert_eq!(retry_after_ms(&[pair("retry-after", "1.5")]), Some(1500));
    let both = [pair("retry-after", "20"), pair("retry-after-ms", "150")];
    assert_eq!(retry_after_ms(&both), Some(150));
    let dated = [pair("retry-after", "Mon, 14 Dec 2026 21:30:00 GMT")];
    assert_eq!(retry_after_ms(&dated), None);
    assert_eq!(retry_after_ms(&[pair("retry-after", "-3")]), None);
}
