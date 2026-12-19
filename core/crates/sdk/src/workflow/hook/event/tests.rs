use super::*;

#[test]
fn every_built_in_event_names_itself() {
    let events = [
        Event::RunStart { input: Value::Null },
        Event::PreStep {
            input: Value::Null,
            state: Value::Null,
        },
        Event::PostStep {
            output: Value::Null,
        },
        Event::StepError {
            failure: Failure::new("x"),
        },
        Event::Transition {
            from: "a".to_string(),
            to: "b".to_string(),
            diff: Diff::default(),
        },
        Event::Parked {
            wake: None,
            signals: Vec::new(),
        },
        Event::Resumed { at: 5 },
        Event::RunEnd {
            outcome: Outcome::Cancelled,
        },
    ];
    let names: Vec<&str> = events.iter().map(Event::name).collect();
    assert_eq!(names, BUILT_IN);
}

#[test]
fn a_custom_event_takes_a_name_of_its_own() {
    let event = custom("BudgetSpent", Value::Bool(true)).unwrap();
    assert_eq!(event.name(), "BudgetSpent");
    assert!(
        custom(" ", Value::Null)
            .unwrap_err()
            .contains("needs a name")
    );
    assert!(
        custom("PreStep", Value::Null)
            .unwrap_err()
            .contains("fires itself")
    );
    assert!(custom("Resumed", Value::Null).is_err());
}
