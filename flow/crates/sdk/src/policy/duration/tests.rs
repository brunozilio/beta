use super::*;

#[test]
fn reads_each_unit() {
    assert_eq!(duration("500ms").unwrap(), 500);
    assert_eq!(duration("30s").unwrap(), 30_000);
    assert_eq!(duration("5m").unwrap(), 300_000);
    assert_eq!(duration("2h").unwrap(), 7_200_000);
    assert_eq!(duration("7d").unwrap(), 604_800_000);
    assert_eq!(duration(" 0s ").unwrap(), 0);
}

#[test]
fn refuses_text_without_a_number_or_a_known_unit() {
    for wrong in [
        "", "ms", "5", "5 m", "5M", "1.5s", "-5s", "5mm", "5w", "five s", "5s5",
    ] {
        assert!(duration(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn explains_how_to_write_a_duration() {
    let error = duration("soon").unwrap_err();
    assert!(error.contains("\"500ms\""), "{error}");
    assert!(duration("5y").unwrap_err().contains("ms, s, m, h or d"));
}

#[test]
fn refuses_a_duration_that_overflows_or_leaves_the_safe_range() {
    assert!(
        duration("99999999999999999999999d")
            .unwrap_err()
            .contains("too long")
    );
    assert!(duration("200000000000d").unwrap_err().contains("too long"));
    assert_eq!(duration("9007199254740991ms").unwrap(), LARGEST);
}
