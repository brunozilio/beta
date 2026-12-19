use super::*;
use ports::Clock as _;

#[test]
fn now_is_unix_milliseconds_and_never_goes_back() {
    let first = Clock.now_ms();
    assert!(first > 1_700_000_000_000);
    assert!(Clock.now_ms() >= first);
}

#[test]
fn sleep_waits_at_least_the_given_time() {
    let before = Clock.now_ms();
    Clock.sleep(1);
    assert!(Clock.now_ms() - before >= 1000);
}
