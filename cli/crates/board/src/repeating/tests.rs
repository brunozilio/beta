use super::{FIELD, repeats};
use crate::card::{Card, spoken};
use crate::value::whole;
use json::Value;

const WHY: &str = "HTTP 400: Unsupported content type";

fn told(kinds: &[(&str, &str)]) -> Vec<Value> {
    kinds
        .iter()
        .map(|(kind, words)| spoken(kind, words))
        .collect()
}

#[test]
fn the_same_error_counts_once_for_each_try_however_often_a_try_said_it() {
    let one = [("error", WHY), ("error", WHY)];
    let next = [("user", "go on"), ("error", WHY)];
    assert_eq!(repeats(&told(&one)), Some(1));
    assert_eq!(repeats(&told(&[&one[..], &next, &next].concat())), Some(3));
    let other = [("error", "HTTP 500"), ("user", "go on"), ("error", WHY)];
    assert_eq!(repeats(&told(&other)), Some(1));
    let worked = [("error", WHY), ("user", "a"), ("result", "ok")];
    assert_eq!(repeats(&told(&[&worked[..], &next].concat())), Some(1));
    assert_eq!(repeats(&told(&[("user", "go on")])), None);
    assert_eq!(repeats(&[]), None);
}

#[test]
fn an_error_that_only_names_another_request_is_the_same() {
    let named = |id: &str| format!("overloaded (request req_{id})");
    let (one, two) = (named("0a1b2c3d4e5f"), named("9f8e7d6c5b4a"));
    let all = [("error", one.as_str()), ("user", "again"), ("error", &two)];
    assert_eq!(repeats(&told(&all)), Some(2));
}

#[test]
fn a_task_keeps_the_count_as_its_errors_come() {
    let mut card = Card::blank("c", Vec::new());
    card.push(spoken("error", WHY));
    card.push(spoken("user", "go on"));
    card.push(spoken("error", WHY));
    assert_eq!(whole(&card.0, FIELD), Some(2));
}
