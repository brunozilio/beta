use super::{claimed, kept, owe, owed, read, summary};
use crate::card::{Card, item};
use crate::errands::Errands;
use crate::events::Folded;
use crate::remembering::Fact;
use crate::runner::Ended;
use crate::testing::parsed;
use crate::value::string;
use std::sync::Arc;

#[test]
fn an_ended_turn_is_kept_whole_enough_to_finish_later() {
    let ended = Ended {
        folded: Folded {
            result: Some("Done".to_string()),
            facts: vec![
                Fact::new("uses sh"),
                Fact {
                    note: Some(3),
                    text: String::new(),
                },
            ],
            plan: Some("# Plan".to_string()),
            review: Some(parsed(r#"{"clusters":[]}"#)),
            ..Folded::default()
        },
        ok: true,
        line: "go".to_string(),
    };
    let again = read(&parsed(&kept(&ended).to_json()));
    assert_eq!(again.folded, ended.folded);
    assert!(again.ok && again.line == "go");
}

#[test]
fn only_one_delivery_is_claimed_and_none_while_a_turn_is_owed() {
    let mut card = Card::blank("a", Vec::new());
    assert!(!owed(&card));
    assert!(claimed(&mut card).is_some() && owed(&card));
    assert!(claimed(&mut card).is_none());
    let mut card = Card::blank("b", Vec::new());
    owe(&mut card, &Ended::default());
    assert!(claimed(&mut card).is_none());
}

#[test]
fn the_summary_is_the_last_result() {
    let mut card = Card::blank("a", Vec::new());
    assert_eq!(summary(&card), "");
    for said in ["one", "two"] {
        card.push(item("result", vec![("text", string(said))]));
    }
    assert_eq!(summary(&card), "two");
}

#[test]
fn an_errand_counts_until_the_last_one_of_the_task_ends() {
    let errands = Arc::new(Errands::default());
    let (one, two) = (errands.begin("a"), errands.begin("a"));
    drop(one);
    assert!(errands.on("a") && !errands.on("b"));
    drop(two);
    assert!(!errands.on("a"));
}
