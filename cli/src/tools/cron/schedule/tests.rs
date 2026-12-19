use super::*;

const NOON_UTC: i64 = 1_765_540_800_000;

#[test]
fn every_five_minutes_fires_at_the_next_multiple() {
    let every = Schedule::parse("*/5 * * * *").unwrap();
    let next = every.next_after(NOON_UTC + 61_000, 0).unwrap();
    assert_eq!(next, NOON_UTC + 5 * MINUTE_MS);
}

#[test]
fn a_local_time_is_read_with_the_offset_and_weekdays_count() {
    let nine = Schedule::parse("0 9 * * 1-5").unwrap();
    let next = nine.next_after(NOON_UTC, -180).unwrap();
    let local = next / MINUTE_MS - 180;
    assert_eq!(local.rem_euclid(DAY_MINUTES), 9 * 60);
    let weekday = (local.div_euclid(DAY_MINUTES) + 4).rem_euclid(7);
    assert!((1..=5).contains(&weekday));
    assert_eq!(offset("-0300"), Some(-180));
    assert_eq!(offset("+0530"), Some(330));
}

#[test]
fn a_bad_expression_says_what_cron_wants() {
    assert!(
        Schedule::parse("* * *")
            .unwrap_err()
            .contains("five fields")
    );
    assert!(
        Schedule::parse("61 * * * *")
            .unwrap_err()
            .contains("minute")
    );
    assert!(
        Schedule::parse("x * * * *")
            .unwrap_err()
            .contains("not a number")
    );
    let sunday = Schedule::parse("0 0 * * 7").unwrap();
    assert!(sunday.weekdays[0]);
}
