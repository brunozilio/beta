use crate::between;
use crate::testing::{echo, finish, text};
use json::Value;
use testkit::workflow;

#[test]
fn the_change_between_two_points_lists_what_the_state_gained() {
    let def = workflow("line").chain(&["a", "b"]).build();
    let (driver, _) = finish(&def, Value::Null, echo());
    let completed = driver
        .history
        .iter()
        .position(|entry| entry.event.name() == "StepCompleted")
        .unwrap();
    let change = between(&def, &driver.history, 1, completed + 1).unwrap();
    assert_eq!(change.diff.added, vec!["steps.a".to_string()]);
    assert_eq!(
        change.after.get("steps").and_then(|steps| steps.get("a")),
        Some(&text("a#1"))
    );
    assert_eq!(change.before.get("steps"), Some(&Value::Object(vec![])));
}

#[test]
fn the_same_point_twice_has_an_empty_change() {
    let def = workflow("line").step("a").build();
    let (driver, _) = finish(&def, Value::Null, echo());
    let change = between(&def, &driver.history, 2, 2).unwrap();
    assert!(change.diff.is_empty());
}

#[test]
fn points_outside_the_history_or_reversed_are_refused() {
    let def = workflow("line").step("a").build();
    let (driver, _) = finish(&def, Value::Null, echo());
    assert!(between(&def, &driver.history, 0, 1).is_err());
    assert!(between(&def, &driver.history, 2, 1).is_err());
    assert!(
        between(&def, &driver.history, 1, 99)
            .unwrap_err()
            .contains("compare two points")
    );
}
