use super::Period;

#[test]
fn a_period_is_a_count_of_hours_or_days_all_or_this_session() {
    assert_eq!(Period::parse(""), Ok(Period::Hours(720)));
    assert_eq!(Period::parse("7d"), Ok(Period::Hours(168)));
    assert_eq!(Period::parse(" 48h "), Ok(Period::Hours(48)));
    assert_eq!(Period::parse("all"), Ok(Period::All));
    assert_eq!(Period::parse("session"), Ok(Period::Session));
    assert!(Period::parse("0d").is_err());
    assert!(Period::parse("week").unwrap_err().contains("48h or 14d"));
}

#[test]
fn a_period_reaches_back_from_now_or_keeps_one_session() {
    let scope = Period::Hours(2).scope(10_000_000, "s1");
    assert_eq!((scope.since, scope.only), (2_800_000, None));
    let scope = Period::Session.scope(10_000_000, "s1");
    assert_eq!((scope.since, scope.only), (0, Some("s1")));
    assert_eq!(Period::Hours(48).said(), "last 2 days");
}
