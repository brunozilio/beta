use super::{lasting, monthly, span, spanned, titled, window};
use json::Value;

#[test]
fn spans_read_in_each_language() {
    assert_eq!(span(604_800, "en"), "Week");
    assert_eq!(span(86_400, "pt-BR"), "1 dia");
    assert_eq!(span(172_800, "es"), "2 días");
    assert_eq!(span(7200, "en"), "2 h");
    assert_eq!(span(30, "en"), "1 min");
    assert_eq!(spanned(18_000, "pt-BR"), "Sessão (5 h)");
}

#[test]
fn a_window_starts_one_span_before_it_resets() {
    let found = window(
        "five_hour",
        "Session",
        42.0,
        Some("2026-11-23T18:00:00.123Z".to_string()),
    );
    assert_eq!(
        lasting(found, 18_000).starts_at.as_deref(),
        Some("2026-11-23T13:00:00.123Z")
    );
}

#[test]
fn a_monthly_window_starts_the_month_before_and_clamps_the_day() {
    let found = window("m", "Month", 1.0, Some("2026-03-31T00:00:00Z".to_string()));
    assert_eq!(
        monthly(found).starts_at.as_deref(),
        Some("2026-02-28T00:00:00Z")
    );
    let january = window("m", "Month", 1.0, Some("2026-01-15T00:00:00Z".to_string()));
    assert_eq!(
        monthly(january).starts_at.as_deref(),
        Some("2025-12-15T00:00:00Z")
    );
}

#[test]
fn titles_replace_separators_and_capitalise() {
    assert_eq!(
        titled(&Value::String("pro_plus".to_string())).as_deref(),
        Some("Pro plus")
    );
    assert_eq!(titled(&Value::Null), None);
}
