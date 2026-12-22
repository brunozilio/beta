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
            cache_read: Some(900),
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
        "{\"type\":\"spent\",\"session\":\"one\",\"usage\":{\"calls\":1,\"input\":12,\"output\":3,\"cache_read\":900,\"cache_write\":0,\"cost\":0.5,\"priced\":true}}\n"
    );
}

#[test]
fn a_session_picked_up_again_tells_all_it_spent_before_and_whether_its_cost_is_known() {
    let call = |cost: Option<f64>| Call {
        part: "main".to_string(),
        model: "p:m".to_string(),
        at: 0,
        took: 1,
        usage: sdk::Usage {
            input: Some(3),
            cache_read: Some(900),
            ..Default::default()
        },
        cost,
        task: None,
    };
    let told = |calls: Vec<Call>| {
        let line = super::whole("one", &harness::Spend::new(calls));
        assert_eq!(line.get("whole"), Some(&json::Value::Bool(true)));
        let usage = line.get("usage").unwrap();
        (
            usage.get("cache_read").cloned(),
            usage.get("priced").cloned(),
        )
    };
    let sum = Some(json::Value::Number(1800.0));
    let known = |known: bool| Some(json::Value::Bool(known));
    assert_eq!(
        told(vec![call(Some(0.5)), call(Some(0.5))]),
        (sum.clone(), known(true))
    );
    assert_eq!(told(vec![call(Some(0.5)), call(None)]), (sum, known(false)));
}
