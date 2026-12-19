use super::until;
use crate::workflow::testing::{number, object, text};
use sdk::workflow::At;

#[test]
fn an_until_reads_a_fixed_time_as_given() {
    assert_eq!(until(&At::Time(42), &object(&[])), Some(42));
}

#[test]
fn an_until_reads_a_whole_number_from_the_state() {
    let state = object(&[("input", object(&[("at", number(7.0))]))]);
    assert_eq!(until(&At::Path("input.at".to_string()), &state), Some(7));
}

#[test]
fn an_until_refuses_a_missing_fractional_or_textual_time() {
    let path = At::Path("input.at".to_string());
    for value in [number(1.5), text("soon"), number(f64::INFINITY)] {
        let state = object(&[("input", object(&[("at", value)]))]);
        assert_eq!(until(&path, &state), None);
    }
    assert_eq!(until(&path, &object(&[])), None);
}
