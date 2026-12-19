use super::parse;

#[test]
fn an_offset_from_date_is_read_in_seconds() {
    assert_eq!(parse("-0300"), Some(-10_800));
    assert_eq!(parse("+0530"), Some(19_800));
    assert_eq!(parse("Z"), None);
}
