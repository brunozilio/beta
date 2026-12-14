use super::{Ended, Stop, Turn, turn_from, turn_json};

#[test]
fn a_turn_comes_back_as_it_was_written() {
    let turn = Turn {
        at: 1_700_000_000_000,
        took: 42_000,
        stop: Stop::Input,
        steps: 7,
        asked: 2,
        planned: Some(9_000),
        cost: Some(0.25),
        ended: Some(Ended {
            messages: 6,
            last: "00ff".to_string(),
        }),
    };
    assert_eq!(turn_from(&turn_json(&turn)), Some(turn));
}

#[test]
fn a_line_that_is_not_a_turn_is_not_read_as_one() {
    let call = json::parse(r#"{"part":"main","model":"m","at":1}"#).unwrap();
    assert_eq!(turn_from(&call), None);
}

#[test]
fn the_last_marker_of_an_answer_says_how_it_ended() {
    assert_eq!(
        Stop::said("checked\nresult: the build passes"),
        Stop::Result
    );
    assert_eq!(Stop::said("Failed: no such repository"), Stop::Failed);
    assert_eq!(Stop::said("needs input: the token"), Stop::Input);
    assert_eq!(Stop::said("all good"), Stop::Done);
    assert!(Stop::Result.resolved() && Stop::Done.resolved());
    assert!(!Stop::Cancelled.resolved());
}
