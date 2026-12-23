use super::{Hands, turned};

#[test]
fn another_session_is_approved_from_nothing() {
    let (mut session, mut hands) = ("one".to_string(), Some(Hands::default()));
    turned((&mut session, &mut hands), "one".to_string());
    assert!(hands.is_some());
    turned((&mut session, &mut hands), "two".to_string());
    assert!(hands.is_none() && session == "two");
}
