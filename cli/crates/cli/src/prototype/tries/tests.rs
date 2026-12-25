use super::*;

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn three_failures_in_a_row_or_ten_minutes_end_in_a_drawing() {
    let mut tries = Tries::default();
    assert!(tries.failed("no port", MINUTE).ends_with(AGAIN));
    assert_eq!(tries.left(), Some(LONGEST - MINUTE));
    tries.shown();
    assert!(tries.failed("no port", MINUTE).ends_with(AGAIN));
    assert!(tries.failed("no port", MINUTE).ends_with(AGAIN));
    let last = tries.failed("no port", MINUTE);
    assert!(last.starts_with("no port") && last.ends_with(GIVE_UP));
    assert_eq!(tries.left(), None);
    let mut slow = Tries::default();
    assert!(slow.failed("slow", LONGEST).ends_with(GIVE_UP));
}
