use super::{FOLDER, TITLE, owe, owing, step};
use crate::card::Card;
use crate::value::{object, text};

#[test]
fn each_step_is_owed_apart_and_a_new_one_of_the_same_kind_takes_its_place() {
    let mut card = Card::blank("a", Vec::new());
    assert!(!owing(&card));
    owe(&mut card, TITLE, object(Vec::new()));
    let first = step(&card, TITLE).unwrap();
    owe(&mut card, FOLDER, object(Vec::new()));
    owe(&mut card, TITLE, object(Vec::new()));
    let second = step(&card, TITLE).unwrap();
    assert_ne!(text(&first, "id"), text(&second, "id"));
    assert!(step(&card, FOLDER).is_some() && owing(&card));
}
