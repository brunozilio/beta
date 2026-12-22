use super::{begin, begun, joined, left, starts, unheard};
use crate::card::Card;
use crate::resuming::CARRY_ON;

fn lost(words: &str) -> Card {
    let mut card = Card::blank("a", Vec::new());
    begin(&mut card, (words, &["p.png".to_string()]), "working");
    assert!(starts(&card) && !unheard(&card));
    assert!(left(&mut card) && !starts(&card));
    card
}

#[test]
fn what_the_agent_never_heard_is_said_in_place_of_carry_on_and_before_anything_else() {
    let mut card = lost("The plan is approved");
    let pictures = vec!["p.png".to_string()];
    let carried = joined(&mut card, (CARRY_ON.to_string(), Vec::new()));
    assert_eq!(carried, ("The plan is approved".to_string(), pictures));
    assert!(!unheard(&card));
    let plain = joined(&mut card, ("hi".to_string(), Vec::new()));
    assert_eq!(plain, ("hi".to_string(), Vec::new()));
    let mut card = lost("The plan is approved");
    let both = joined(&mut card, ("faster".to_string(), Vec::new()));
    assert_eq!(both.0, "The plan is approved\n\nfaster");
}

#[test]
fn a_start_that_reached_the_agent_leaves_nothing_and_a_command_waits_apart() {
    let mut card = Card::blank("a", Vec::new());
    begin(&mut card, ("go", &[]), "working");
    begun(&mut card);
    assert!(!left(&mut card) && !unheard(&card));
    let mut card = lost("go");
    assert_eq!(
        joined(&mut card, ("/usage".to_string(), Vec::new())).0,
        "/usage"
    );
    assert!(unheard(&card));
}
