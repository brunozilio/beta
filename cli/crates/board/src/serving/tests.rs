use super::{NEEDS, modeled, told};
use crate::testing::{card, parsed};
use crate::value::text;

fn event(provider: &str, from: &str) -> json::Value {
    parsed(&format!(
        r#"{{"type":"account","provider":"{provider}","from":"{from}"}}"#
    ))
}

#[test]
fn a_task_whose_own_account_left_says_once_that_the_server_s_took_over() {
    let mut card = card("{}");
    for (from, notes) in [("own", 0), ("server", 1), ("server", 1)] {
        told(&mut card, &event("claude", from));
        assert_eq!(card.items().len(), notes);
    }
    let note = &card.items()[0];
    assert_eq!(
        (
            text(note, "kind"),
            text(note, "about"),
            text(note, "provider")
        ),
        ("note", "account", "claude")
    );
}

#[test]
fn a_change_of_provider_is_no_change_of_account() {
    let mut card = card("{}");
    told(&mut card, &event("openai", "own"));
    told(&mut card, &event("claude", "server"));
    assert!(card.items().is_empty());
}

#[test]
fn a_provider_with_no_account_is_what_the_task_needs_and_an_unknown_answer_is_nothing() {
    let mut card = card("{}");
    told(&mut card, &event("claude", ""));
    told(&mut card, &event("", "none"));
    assert_eq!(card.text(NEEDS), "");
    told(&mut card, &event("claude", "none"));
    assert_eq!(card.text(NEEDS), "account:claude");
}

#[test]
fn only_a_task_with_a_model_may_begin() {
    assert!(modeled(&card("{}")).is_err());
    assert!(modeled(&card(r#"{"model":"a:one"}"#)).is_ok());
}
