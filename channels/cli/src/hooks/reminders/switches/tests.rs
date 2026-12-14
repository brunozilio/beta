use super::{reminded, reminder_problems, switched};
use json::Value;

const NAMES: [&str; 3] = ["verify", "todo", "meter"];

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn every_reminder_speaks_unless_the_setting_turns_it_or_all_of_them_off() {
    assert!(reminded(None, "verify"));
    assert!(reminded(Some(&Value::Bool(true)), "verify"));
    assert!(!reminded(Some(&Value::Bool(false)), "verify"));
    let some = parsed(r#"{"verify":false,"todo":true}"#);
    assert!(!reminded(Some(&some), "verify"));
    assert!(reminded(Some(&some), "todo"));
    assert!(reminded(Some(&some), "meter"));
}

#[test]
fn switching_one_keeps_the_others_and_ends_with_the_shortest_setting() {
    assert_eq!(switched(None, &NAMES, "todo", true), None);
    let one = switched(None, &NAMES, "todo", false);
    assert_eq!(
        one.as_ref().map(Value::to_json).as_deref(),
        Some(r#"{"todo":false}"#)
    );
    assert_eq!(switched(one.as_ref(), &NAMES, "todo", true), None);
    let all = Value::Bool(false);
    let back = switched(Some(&all), &NAMES, "meter", true);
    assert_eq!(
        back.as_ref().map(Value::to_json).as_deref(),
        Some(r#"{"verify":false,"todo":false}"#)
    );
    assert_eq!(switched(back.as_ref(), &NAMES, "meter", false), Some(all));
}

#[test]
fn an_unknown_name_or_a_wrong_value_is_named_with_what_to_write() {
    assert!(reminder_problems(None, &NAMES).is_empty());
    assert!(reminder_problems(Some(&Value::Bool(false)), &NAMES).is_empty());
    let wrong = parsed(r#"{"verfy":false,"todo":"no","meter":false}"#);
    let problems = reminder_problems(Some(&wrong), &NAMES);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("`verfy`") && problems[0].contains("verify, todo, meter"));
    assert!(problems[1].contains("`todo`") && problems[1].contains("true or false"));
    let shape = reminder_problems(Some(&Value::Array(Vec::new())), &NAMES);
    assert!(shape[0].contains("give false"), "{shape:?}");
}
