use super::civil_from_days;

#[test]
fn a_day_count_from_the_epoch_is_the_civil_date() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
    assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    assert_eq!(civil_from_days(20_798), (2026, 12, 11));
}
