use super::{ASK, EDIT, FIELD, FREE, choose, chosen, started};
use crate::asks::allowed_already;
use crate::card::Card;
use crate::resuming::mode_of;
use crate::testing::parsed;
use crate::value::string;
use json::Value;

const EDITS: &str = r#"{"ask":"permission","tool":"Edit"}"#;

fn card(column: &str) -> Card {
    let mut card = Card::blank("c", vec![("planState", string("accepted"))]);
    card.say("column", column);
    card
}

#[test]
fn a_task_builds_in_the_mode_it_was_given_and_never_plans_in_it() {
    for mode in [ASK, EDIT, FREE] {
        for (column, wanted) in [
            ("backlog", "plan"),
            ("planning", "plan"),
            ("working", mode),
            ("review", mode),
        ] {
            let mut card = card(column);
            choose(&mut card, mode);
            assert_eq!(mode_of(&card), wanted, "{column}");
        }
    }
    assert_eq!(
        (mode_of(&card("working")), chosen(&card("working"))),
        (EDIT, None)
    );
}

#[test]
fn asking_forgets_that_every_edit_was_allowed() {
    let mut card = card("working");
    card.set("allowEdits", Value::Bool(true));
    assert!(allowed_already(&card, &parsed(EDITS)));
    choose(&mut card, ASK);
    assert!(!allowed_already(&card, &parsed(EDITS)));
    choose(&mut card, FREE);
    assert!(allowed_already(&card, &parsed(EDITS)));
}

#[test]
fn a_choice_made_while_the_agent_works_is_the_card_s_mode_at_once_but_never_over_a_plan() {
    let mut card = card("working");
    card.say("state", "running");
    card.say("mode", EDIT);
    choose(&mut card, FREE);
    assert!(card.is("mode", FREE));
    card.say("column", "planning");
    card.say("mode", "plan");
    choose(&mut card, ASK);
    assert!(card.is("mode", "plan") && card.is(FIELD, ASK));
}

#[test]
fn a_new_task_starts_in_the_mode_asked_for_and_free_only_where_commands_are_contained() {
    let given = |mode: &str| parsed(&format!(r#"{{"buildMode":"{mode}"}}"#));
    assert_eq!(started(&given(ASK), false), Some((FIELD, string(ASK))));
    assert_eq!(started(&given(FREE), true), Some((FIELD, string(FREE))));
    assert_eq!(started(&given(FREE), false), None);
    assert_eq!(started(&given("plan"), true), None);
}
