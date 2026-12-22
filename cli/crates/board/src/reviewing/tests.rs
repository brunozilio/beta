use super::{gated, opens, tell, told};
use crate::card::Card;

#[test]
fn only_a_task_whose_pull_request_opened_in_review_keeps_what_was_read_of_it() {
    let mut card = Card::blank("a", Vec::new());
    tell(&mut card, "print", "p1");
    assert!(!gated(&card) && told(&card, "print").is_empty());
    opens(&mut card);
    tell(&mut card, "print", "p1");
    opens(&mut card);
    assert_eq!(told(&card, "print"), "p1");
}
