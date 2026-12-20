use super::{read, written};

#[test]
fn a_time_is_read_with_its_fraction_and_its_zone() {
    assert_eq!(read("1970-01-02T00:00:01Z"), Some(86_401_000));
    assert_eq!(read("1970-01-02T00:00:01.25Z"), Some(86_401_250));
    assert_eq!(read("1970-01-02T00:00:01.1234567Z"), Some(86_401_123));
    assert_eq!(read("1970-01-02T01:00:00+01:00"), Some(86_400_000));
    assert_eq!(read("1970-01-01T22:30:00-01:30"), Some(86_400_000));
    assert_eq!(written(86_401_000), "1970-01-02T00:00:01Z");
    assert_eq!(read(&written(1_767_225_600_000)), Some(1_767_225_600_000));
}

#[test]
fn what_is_not_a_whole_time_is_refused() {
    for wrong in [
        "",
        "1970-01-02",
        "1970-01-02T00:00:01",
        "1970-13-02T00:00:01Z",
        "2026-02-30T00:00:00Z",
        "1970-01-02T24:00:00Z",
        "1970-01-02T00:00Z",
        "1970-01-02T00:00:01.Z",
        "1970-01-02T00:00:01+1:00",
        "+970-01-02T00:00:01Z",
        "1970-01-02T00:00:01éZ",
        "1970-01-02T00:00:01+é",
    ] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
}
