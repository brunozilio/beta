use super::{Cursor, Frame, Stage, State, set};
use crate::workflow::testing::{number, object};
use json::Value;

#[test]
fn the_state_value_holds_the_input_the_steps_and_the_signals() {
    let mut state = State::new("w", 1, &number(1.0));
    set(&mut state.steps, "a", number(2.0));
    set(&mut state.steps, "a", number(3.0));
    set(&mut state.signals, "go", Value::Bool(true));
    assert_eq!(
        state.value(),
        object(&[
            ("input", number(1.0)),
            ("steps", object(&[("a", number(3.0))])),
            ("signals", object(&[("go", Value::Bool(true))])),
        ])
    );
}

#[test]
fn a_cursor_knows_the_parallels_it_runs_inside() {
    let cursor = Cursor {
        node: "x".to_string(),
        visit: 1,
        stage: Stage::Entered,
        carry: Value::Null,
        frames: vec![Frame {
            parallel: "fan".to_string(),
            visit: 2,
            branch: "x".to_string(),
        }],
        first_scheduled: None,
        failure: None,
    };
    assert!(cursor.within("fan", 2));
    assert!(!cursor.within("fan", 1));
    assert!(cursor.is("x", 1));
}

#[test]
fn visits_count_up_from_one_for_each_node() {
    let mut state = State::new("w", 1, &Value::Null);
    assert_eq!(state.next_visit("a"), Ok(1));
    assert_eq!(state.next_visit("a"), Ok(2));
    assert_eq!(state.next_visit("b"), Ok(1));
    state.visits.insert("c".to_string(), u32::MAX);
    assert!(state.next_visit("c").is_err());
}
