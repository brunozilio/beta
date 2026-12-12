use super::{instant_seconds, spoken};

#[test]
fn an_instant_is_read_and_said_the_way_a_person_says_it() {
    let reset = instant_seconds("2026-12-11T01:00:00.382Z").unwrap();
    assert_eq!(spoken(reset), "Dec 11 at 1am");
    assert_eq!(spoken(reset - 3 * 3600), "Dec 10 at 10pm");
    assert_eq!(spoken(reset + 11 * 3600 + 30 * 60), "Dec 11 at 12:30pm");
    assert_eq!(instant_seconds("soon"), None);
}
