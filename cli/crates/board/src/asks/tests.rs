use super::{Answered, allowed_already, answered, meant, pending, reserve};
use crate::card::Card;
use crate::testing::parsed;
use crate::value::{object, text};
use json::Value;

fn given(ask: &str, body: &str) -> Result<Answered, String> {
    answered(&parsed(ask), &parsed(body))
}

fn sent(answered: &Answered) -> String {
    object(answered.reply.clone()).to_json()
}

const EDIT: &str = r#"{"ask":"permission","tool":"Edit"}"#;
const BASH: &str = r#"{"ask":"permission","tool":"Bash"}"#;
const TWO: &str =
    r#"{"ask":"question","questions":[{"header":"A","text":"a?"},{"header":"B","text":"b?"}]}"#;
const PLAN: &str = r#"{"ask":"review"}"#;

#[test]
fn only_a_question_still_waiting_is_reserved_and_only_once() {
    for (status, taken) in [("pending", true), ("expired", false), ("answered", false)] {
        let items = format!(r#"[{{"id":"q","kind":"ask","status":"{status}"}}]"#);
        let mut card = Card::blank("c", vec![("items", parsed(&items))]);
        assert_eq!(reserve(&mut card, "q"), taken, "{status}");
        let now = if taken { "answered" } else { status };
        assert_eq!(text(&card.items()[0], "status"), now);
        assert!(!reserve(&mut card, "q"));
    }
}

#[test]
fn allowing_all_edits_is_remembered_and_never_widens_to_commands() {
    let edit = given(EDIT, r#"{"choice":"always"}"#).unwrap();
    assert_eq!(sent(&edit), r#"{"type":"permission","allow":true}"#);
    assert!(edit.allow_edits);
    assert!(given(BASH, r#"{"choice":"always"}"#).is_err());
    let scoped = r#"{"ask":"permission","tool":"Bash","always":"Bash(cargo test:*)"}"#;
    let bash = given(scoped, r#"{"choice":"always"}"#).unwrap();
    assert_eq!(
        sent(&bash),
        r#"{"type":"permission","allow":true,"always":true}"#
    );
    assert_eq!(bash.said, "Always allow Bash(cargo test:*)");
    assert!(!bash.allow_edits);
    assert!(given(EDIT, "{}").is_err());
}

#[test]
fn telling_the_agent_what_to_do_instead_denies_and_carries_the_words() {
    let told = given(EDIT, r#"{"choice":"instead","text":"use a fixture"}"#).unwrap();
    assert_eq!(sent(&told), r#"{"type":"permission","allow":false}"#);
    assert_eq!(told.instead.as_deref(), Some("use a fixture"));
}

#[test]
fn a_question_takes_one_answer_list_each_or_is_dismissed_whole() {
    assert!(given(TWO, r#"{"answers":[["x"]]}"#).is_err());
    let both = given(TWO, r#"{"answers":[["x"],["y","z"]]}"#).unwrap();
    assert_eq!(
        sent(&both),
        r#"{"type":"answer","answers":[["x"],["y","z"]]}"#
    );
    assert_eq!(both.said, "A: x\nB: y, z");
    let none = given(TWO, r#"{"dismiss":true}"#).unwrap();
    assert_eq!(sent(&none), r#"{"type":"answer","answers":[[],[]]}"#);
    assert_eq!(none.said, "Dismissed without an answer");
}

#[test]
fn a_plan_review_maps_the_verdicts_to_the_modes_they_leave() {
    assert_eq!(
        given(PLAN, r#"{"verdict":"bypass"}"#).unwrap().mode,
        Some("bypass")
    );
    assert_eq!(
        given(PLAN, r#"{"verdict":"manual"}"#).unwrap().mode,
        Some("default")
    );
    let gone = given(PLAN, r#"{"verdict":"dismiss"}"#).unwrap();
    assert_eq!(sent(&gone), r#"{"type":"review","verdict":"dismissed"}"#);
    assert_eq!(gone.mode, None);
    assert!(given(PLAN, r#"{"verdict":"change"}"#).is_err());
}

#[test]
fn comments_on_the_plan_keep_it_in_planning_and_quote_what_they_are_about() {
    let body = r#"{"verdict":"change","comments":[{"quote":"never below zero","text":"Keep the balance"},{"quote":"","text":"dropped"}]}"#;
    let told = given(PLAN, body).unwrap();
    assert_eq!((told.mode, told.comments.len()), (None, 1));
    assert_eq!(
        sent(&told),
        r#"{"type":"review","verdict":"change","text":"On \"never below zero\": Keep the balance"}"#
    );
}

#[test]
fn edits_pass_without_asking_once_allowed_and_the_newest_open_ask_is_the_pending_one() {
    let mut card = Card::blank("c", vec![("allowEdits", Value::Bool(true))]);
    assert!(allowed_already(&card, &parsed(EDIT)));
    assert!(!allowed_already(&card, &parsed(BASH)));
    for (id, status) in [(1, "answered"), (2, "pending")] {
        card.push(parsed(&format!(
            r#"{{"id":"i{id}","kind":"ask","asked":{id},"status":"{status}"}}"#
        )));
    }
    assert_eq!(pending(&card, None).map(|ask| text(ask, "id")), Some("i2"));
    assert_eq!(pending(&card, Some(1)), None);
}

#[test]
fn only_an_answer_that_carries_words_of_its_own_tells_the_agent_something() {
    let picked = r#"{"ask":"question","questions":[{"header":"A","text":"a?","choices":[{"label":"red"}]}]}"#;
    assert!(!given(picked, r#"{"answers":[["red"]]}"#).unwrap().tells);
    assert!(given(picked, r#"{"answers":[["!ls"]]}"#).unwrap().tells);
    assert!(!given(picked, r#"{"dismiss":true}"#).unwrap().tells);
    for plain in ["yes", "no"] {
        let body = format!(r#"{{"choice":"{plain}"}}"#);
        assert!(!given(BASH, &body).unwrap().tells);
    }
    let instead = r#"{"choice":"instead","text":"!ls"}"#;
    assert!(given(BASH, instead).unwrap().tells);
    for verdict in ["accept", "dismiss", "manual", "bypass"] {
        let body = format!(r#"{{"verdict":"{verdict}"}}"#);
        assert!(!given(PLAN, &body).unwrap().tells);
    }
    let change = r#"{"verdict":"change","text":"!ls"}"#;
    assert!(given(PLAN, change).unwrap().tells);
}

#[test]
fn only_the_auto_mode_verdict_lifts_the_approval_gate() {
    for verdict in ["accept", "dismiss", "manual"] {
        let body = format!(r#"{{"verdict":"{verdict}"}}"#);
        assert!(!given(PLAN, &body).unwrap().lifts);
    }
    assert!(given(PLAN, r#"{"verdict":"bypass"}"#).unwrap().lifts);
    assert!(!given(EDIT, r#"{"choice":"always"}"#).unwrap().lifts);
}

#[test]
fn a_hook_s_confirmation_on_an_edit_always_reaches_a_person() {
    let confirm = r#"{"ask":"permission","tool":"Write","reason":"the sensitive guardrail asks: a card number"}"#;
    let allowing = Card::blank("c", vec![("allowEdits", Value::Bool(true))]);
    assert!(!allowed_already(&allowing, &parsed(confirm)));
    let working = Card::blank("c", vec![("column", Value::String("working".to_string()))]);
    assert!(allowed_already(&working, &parsed(EDIT)));
    assert!(!allowed_already(&working, &parsed(confirm)));
    let plain = r#"{"ask":"permission","tool":"Write","reason":null}"#;
    assert!(allowed_already(&working, &parsed(plain)));
}

#[test]
fn an_answer_reaches_only_the_request_it_was_given_to_although_the_numbers_start_over() {
    let ask = |id: &str, status: &str| {
        format!(r#"{{"id":"{id}","kind":"ask","ask":"permission","asked":1,"status":"{status}"}}"#)
    };
    let card = |items: &[String]| {
        let items = parsed(&format!("[{}]", items.join(",")));
        Card::blank("c", vec![("items", items)])
    };
    let again = card(&[ask("old", "expired"), ask("new", "pending")]);
    assert!(meant(&again, 1, "new").is_ok());
    assert!(meant(&again, 1, "old").is_err() && meant(&again, 1, "").is_err());
    let answered = card(&[ask("old", "answered"), ask("new", "pending")]);
    assert!(meant(&answered, 1, "").is_err());
    assert!(meant(&card(&[ask("old", "answered")]), 1, "old").is_err());
    let first = card(&[ask("new", "pending")]);
    assert!(meant(&first, 1, "new").is_ok() && meant(&first, 1, "").is_err());
    let question =
        parsed(r#"[{"id":"q","kind":"ask","ask":"question","asked":1,"status":"pending"}]"#);
    assert!(meant(&Card::blank("c", vec![("items", question)]), 1, "").is_ok());
    assert!(meant(&first, 1, "old").is_err());
}
