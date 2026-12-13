use super::elapsed;

#[test]
fn elapsed_time_is_said_in_seconds_then_minutes_and_seconds() {
    assert_eq!(elapsed(8), "8s");
    assert_eq!(elapsed(60), "1m 0s");
    assert_eq!(elapsed(135), "2m 15s");
}
