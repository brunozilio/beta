use super::{Call, Spending, Told};

#[test]
fn a_conversation_is_named_once_when_it_is_first_kept_and_again_when_it_changes() {
    let told = Told::new(Vec::new());
    for session in ["one", "one", "two"] {
        told.kept(session);
    }
    let held = told.0.into_inner().unwrap();
    assert_eq!(
        String::from_utf8(held.0).unwrap(),
        "{\"type\":\"session\",\"session\":\"one\"}\n{\"type\":\"session\",\"session\":\"two\"}\n"
    );
}

#[test]
fn each_model_call_tells_what_it_spent_as_it_ends() {
    let spending = Spending::new(Vec::new());
    let call = Call {
        part: "main".to_string(),
        model: "p:m".to_string(),
        at: 0,
        took: 1,
        usage: sdk::Usage {
            input: Some(12),
            output: Some(3),
            ..Default::default()
        },
        cost: Some(0.5),
        task: None,
    };
    spending.told("one", &call);
    let held = spending.0.into_inner().unwrap();
    assert_eq!(
        String::from_utf8(held).unwrap(),
        "{\"type\":\"spent\",\"session\":\"one\",\"usage\":{\"input\":12,\"output\":3,\"cost\":0.5}}\n"
    );
}

#[test]
fn a_session_picked_up_again_tells_all_it_spent_before() {
    let total = harness::Spent {
        calls: 2,
        input: 30,
        output: 4,
        ..Default::default()
    };
    let line = super::whole("one", &total);
    assert_eq!(line.get("whole"), Some(&json::Value::Bool(true)));
    let usage = line.get("usage").unwrap();
    assert_eq!(usage.get("input").and_then(json::Value::as_f64), Some(30.0));
}
