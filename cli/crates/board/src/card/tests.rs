use super::{Card, item_id, mode_for, short};

#[test]
fn a_card_starts_in_the_backlog_planning_and_takes_the_fields_given() {
    let card = Card::blank("c1", vec![("title", crate::value::string("Ship"))]);
    assert!(card.is("title", "Ship") && card.is("column", "backlog") && card.is("mode", "plan"));
    assert!(card.0.get("model").is_none() && card.0.get("owner").is_none());
    assert_eq!(mode_for("working"), "accept_edits");
    assert_eq!(mode_for("review"), "default");
}

#[test]
fn every_item_has_an_id_of_its_own() {
    assert_ne!(item_id(), item_id());
    assert_eq!(
        (short(0), short(35), short(36)),
        ("0".into(), "z".into(), "10".into())
    );
}
