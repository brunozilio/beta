use super::*;

#[test]
fn the_code_shows_only_until_a_phone_pairs_and_a_linked_session_offers_options() {
    assert_eq!(opening(false, false), Opening::Code);
    assert_eq!(opening(false, true), Opening::Notice);
    assert_eq!(opening(true, true), Opening::Options);
    assert_eq!(opening(true, false), Opening::Options);
}
