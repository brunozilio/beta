use crate::ai_providers::wires::{classify_with, messages};
use sdk::{Kind, Refusal, Refused};

const BODY: &str = r#"{"type":"error","error":{"type":"rate_limit_error","message":"This request would exceed your account's rate limit. Please try again later."}}"#;

fn refused(status: u16, headers: &[(&str, &str)]) -> Refusal {
    let headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    classify_with(
        messages::classify,
        &Refused {
            status,
            headers: &headers,
            body: BODY,
        },
    )
}

#[test]
fn a_spent_plan_window_is_not_tried_again_and_says_when_it_resets() {
    let found = refused(
        429,
        &[
            ("anthropic-ratelimit-unified-status", "rejected"),
            (
                "anthropic-ratelimit-unified-representative-claim",
                "five_hour",
            ),
            ("anthropic-ratelimit-unified-reset", "1797283800"),
            ("retry-after", "11520"),
        ],
    );
    assert_eq!(found.kind, Kind::Provider);
    assert_eq!(
        found.message,
        "This request would exceed your account's rate limit. Please try again later; it resets at 2026-12-14T21:30:00Z"
    );
    let silent = refused(429, &[("Anthropic-Ratelimit-Unified-Status", "Rejected")]);
    assert_eq!(
        (silent.kind, silent.message.as_str()),
        (
            Kind::Provider,
            "This request would exceed your account's rate limit. Please try again later"
        )
    );
}

#[test]
fn a_brief_limit_inside_the_plan_is_still_tried_again() {
    let allowed = refused(
        429,
        &[
            ("anthropic-ratelimit-unified-status", "allowed_warning"),
            ("anthropic-ratelimit-unified-reset", "1797283800"),
        ],
    );
    assert_eq!(allowed.kind, Kind::Overloaded);
    assert_eq!(refused(429, &[]).kind, Kind::Overloaded);
    let busy = refused(529, &[("anthropic-ratelimit-unified-status", "rejected")]);
    assert_eq!(busy.kind, Kind::Overloaded);
}

#[test]
fn an_answer_the_server_says_not_to_send_again_is_not_tried_again() {
    let ended = refused(500, &[("x-should-retry", "false")]);
    assert_eq!(ended.kind, Kind::Provider);
    assert_eq!(
        refused(500, &[("X-Should-Retry", "true")]).kind,
        Kind::Overloaded
    );
    assert_eq!(refused(500, &[]).kind, Kind::Overloaded);
    let waited = refused(429, &[("retry-after", "12")]);
    assert_eq!(
        (waited.kind, waited.retry_after_ms),
        (Kind::Overloaded, Some(12_000))
    );
}
