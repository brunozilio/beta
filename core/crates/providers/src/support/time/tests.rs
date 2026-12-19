use super::{parse, parse_day, saved, shown, valid};

#[test]
fn a_stamp_with_an_offset_reads_back_as_utc() {
    let ms = parse("2026-11-23T18:00:00.123+00:00");
    assert_eq!(ms.map(shown).as_deref(), Some("2026-11-23T18:00:00.123Z"));
    let shifted = parse("2026-11-23T18:00:00-03:00");
    assert_eq!(shifted.map(shown).as_deref(), Some("2026-11-23T21:00:00Z"));
    assert_eq!(parse("1970-01-01T00:00:00Z"), Some(0));
}

#[test]
fn shown_trims_the_fraction_and_saved_keeps_it() {
    assert_eq!(shown(120), "1970-01-01T00:00:00.12Z");
    assert_eq!(shown(0), "1970-01-01T00:00:00Z");
    assert_eq!(saved(0), "1970-01-01T00:00:00Z");
    assert_eq!(saved(120), "1970-01-01T00:00:00.120Z");
}

#[test]
fn text_that_is_not_a_stamp_is_refused() {
    for bad in [
        "",
        "tomorrow",
        "2026-11-23",
        "2026-11-23T18:00",
        "2026-13-01T00:00:00Z",
    ] {
        assert_eq!(parse(bad), None, "{bad}");
    }
    assert!(parse_day("2026-11-23").is_some());
    assert!(valid(0) && !valid(i64::MAX));
}
