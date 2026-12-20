use super::*;

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn sample() -> Value {
    state(
        parsed(r#"{"amount":120,"tags":["vip","eu"],"name":"Ada","meta":{"a":1,"b":[1,2]}}"#),
        vec![(
            "charge".to_string(),
            parsed(r#"{"status":"paid","items":[{"sku":"x"}]}"#),
        )],
        vec![("approved".to_string(), parsed(r#"{"by":"bob"}"#))],
    )
}

fn condition(text: &str) -> Result<Condition, String> {
    Condition::from_json(&parsed(text))
}

fn holds(text: &str) -> bool {
    condition(text).unwrap().holds(&sample())
}

#[test]
fn looks_a_path_up_through_objects_and_list_indexes() {
    let state = sample();
    assert_eq!(lookup(&state, "input.amount"), Some(&Value::Number(120.0)));
    assert_eq!(
        lookup(&state, "steps.charge.items.0.sku").and_then(Value::as_str),
        Some("x")
    );
    assert_eq!(
        lookup(&state, "signals.approved.by").and_then(Value::as_str),
        Some("bob")
    );
    assert_eq!(lookup(&state, "input.tags.9"), None);
    assert_eq!(lookup(&state, "input.amount.cents"), None);
    assert_eq!(lookup(&state, "input.tags.first"), None);
}

#[test]
fn compares_numbers_and_strings_in_order() {
    assert!(holds(r#"{"path":"input.amount","op":"gt","value":100}"#));
    assert!(holds(r#"{"path":"input.amount","op":"ge","value":120}"#));
    assert!(!holds(r#"{"path":"input.amount","op":"lt","value":120}"#));
    assert!(holds(r#"{"path":"input.amount","op":"le","value":120}"#));
    assert!(holds(r#"{"path":"input.name","op":"lt","value":"Bob"}"#));
}

#[test]
fn never_orders_values_of_different_types() {
    assert!(!holds(r#"{"path":"input.amount","op":"gt","value":"100"}"#));
    assert!(!holds(r#"{"path":"input.amount","op":"le","value":"100"}"#));
    assert!(!holds(r#"{"path":"input.missing","op":"lt","value":1}"#));
}

#[test]
fn equality_ignores_the_order_of_object_fields() {
    assert!(holds(
        r#"{"path":"input.meta","op":"eq","value":{"b":[1,2],"a":1}}"#
    ));
    assert!(!holds(
        r#"{"path":"input.meta","op":"eq","value":{"b":[2,1],"a":1}}"#
    ));
    assert!(!holds(r#"{"path":"input.meta","op":"eq","value":{"a":1}}"#));
    assert!(holds(
        r#"{"path":"steps.charge.status","op":"ne","value":"failed"}"#
    ));
}

#[test]
fn a_missing_path_reads_as_null() {
    assert!(holds(
        r#"{"path":"signals.cancelled","op":"eq","value":null}"#
    ));
    assert!(holds(
        r#"{"path":"signals.cancelled","op":"ne","value":true}"#
    ));
}

#[test]
fn in_and_contains_look_inside_lists_and_text() {
    assert!(holds(
        r#"{"path":"steps.charge.status","op":"in","value":["paid","free"]}"#
    ));
    assert!(!holds(
        r#"{"path":"steps.charge.status","op":"in","value":["refunded"]}"#
    ));
    assert!(holds(
        r#"{"path":"input.tags","op":"contains","value":"vip"}"#
    ));
    assert!(holds(
        r#"{"path":"input.name","op":"contains","value":"d"}"#
    ));
    assert!(!holds(
        r#"{"path":"input.amount","op":"contains","value":1}"#
    ));
}

#[test]
fn exists_holds_for_a_present_value_null_included_and_not_for_an_absent_one() {
    assert!(holds(r#"{"path":"signals.approved","op":"exists"}"#));
    assert!(!holds(r#"{"path":"signals.rejected","op":"exists"}"#));
    let with_null = state(parsed(r#"{"x":null}"#), Vec::new(), Vec::new());
    let exists = condition(r#"{"path":"input.x","op":"exists"}"#).unwrap();
    assert!(exists.holds(&with_null));
    let absent = condition(r#"{"path":"input.y","op":"exists"}"#).unwrap();
    assert!(!absent.holds(&with_null));
}

#[test]
fn all_any_and_not_combine_conditions() {
    let gt = r#"{"path":"input.amount","op":"gt","value":100}"#;
    let eq = r#"{"path":"input.name","op":"eq","value":"Eve"}"#;
    assert!(!holds(&format!(r#"{{"all":[{gt},{eq}]}}"#)));
    assert!(holds(&format!(r#"{{"any":[{gt},{eq}]}}"#)));
    assert!(holds(&format!(r#"{{"not":{eq}}}"#)));
    assert!(holds(&format!(
        r#"{{"all":[{gt},{{"not":{{"any":[{eq}]}}}}]}}"#
    )));
}

#[test]
fn writes_every_condition_so_it_reads_back_the_same() {
    let text = r#"{"all":[{"path":"input.a","op":"eq","value":null},
        {"any":[{"path":"steps.s.x","op":"in","value":[1,2]},{"path":"signals.go","op":"exists"}]},
        {"not":{"path":"input.b","op":"contains","value":"z"}},
        {"path":"input.c","op":"ge","value":1.5},{"path":"input.c","op":"le","value":2},
        {"path":"input.c","op":"lt","value":3},{"path":"input.c","op":"gt","value":0},
        {"path":"input.d","op":"ne","value":{"k":[true]}}]}"#;
    let read = condition(text).unwrap();
    let again = Condition::from_json(&json::parse(&read.to_json().to_json()).unwrap()).unwrap();
    assert_eq!(again, read);
}

#[test]
fn refuses_a_malformed_condition_with_what_to_fix() {
    let wrong = [
        (r#"{}"#, "needs \"path\" and \"op\""),
        (r#"[]"#, "must be a JSON object"),
        (
            r#"{"path":"input.a","op":"is","value":1}"#,
            "unknown op \"is\"",
        ),
        (r#"{"path":"input.a","op":"eq"}"#, "needs \"value\""),
        (r#"{"path":"input.a"}"#, "needs \"op\""),
        (
            r#"{"path":"input.a","op":"exists","value":1}"#,
            "takes no \"value\"",
        ),
        (
            r#"{"path":"input.a","op":"in","value":"abc"}"#,
            "must be a list",
        ),
        (
            r#"{"path":"state.a","op":"eq","value":1}"#,
            "must start with input",
        ),
        (r#"{"path":"input..a","op":"eq","value":1}"#, "empty part"),
        (r#"{"path":"input.","op":"eq","value":1}"#, "empty part"),
        (r#"{"path":7,"op":"eq","value":1}"#, "must be a string"),
        (r#"{"all":[]}"#, "at least one condition"),
        (r#"{"all":{}}"#, "must be a list"),
        (r#"{"any":[1]}"#, "condition.any[0] must be a JSON object"),
        (
            r#"{"not":{"path":"input.a","op":"eq","value":1},"path":"input.b"}"#,
            "mixes",
        ),
        (r#"{"all":[],"any":[]}"#, "mixes"),
        (
            r#"{"path":"input.a","op":"eq","value":1,"when":2}"#,
            "unknown field \"when\"",
        ),
    ];
    for (text, expected) in wrong {
        let error = condition(text).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}

#[test]
fn refuses_a_condition_nested_past_the_depth_limit() {
    let leaf = r#"{"path":"input.a","op":"exists"}"#;
    let deep = (0..40).fold(leaf.to_string(), |inner, _| format!(r#"{{"not":{inner}}}"#));
    assert!(condition(&deep).unwrap_err().contains("nests deeper"));
    let fine = (0..10).fold(leaf.to_string(), |inner, _| format!(r#"{{"not":{inner}}}"#));
    assert!(condition(&fine).is_ok());
}

#[test]
fn check_path_accepts_the_three_roots_alone_or_deeper() {
    for path in ROOTS {
        assert!(check_path(path).is_ok());
    }
    assert!(check_path("steps.charge.status").is_ok());
    assert!(check_path("").is_err());
    assert!(check_path("inputs.a").is_err());
}

#[test]
fn every_op_has_a_name() {
    let ops = [
        Op::Eq,
        Op::Ne,
        Op::Lt,
        Op::Le,
        Op::Gt,
        Op::Ge,
        Op::In,
        Op::Contains,
    ];
    let names: Vec<&str> = ops.iter().map(|op| op.name()).collect();
    assert_eq!(
        names,
        ["eq", "ne", "lt", "le", "gt", "ge", "in", "contains"]
    );
}

#[test]
fn a_step_or_signal_whose_name_has_a_dot_is_read_by_its_whole_name() {
    let state = state(
        Value::Null,
        vec![
            ("fetch.user".to_string(), parsed(r#"{"status":"ok"}"#)),
            ("a".to_string(), parsed(r#"{"b":1}"#)),
            ("a.b".to_string(), parsed(r#"{"c":2}"#)),
        ],
        vec![("order.approved".to_string(), parsed(r#"{"by":"ada"}"#))],
    );
    let text = |path: &str| lookup(&state, path).and_then(Value::as_str);
    assert_eq!(text("steps.fetch.user.status"), Some("ok"));
    assert_eq!(text("signals.order.approved.by"), Some("ada"));
    assert!(lookup(&state, "signals.order.approved").is_some());
    assert_eq!(lookup(&state, "steps.a.b"), Some(&Value::Number(1.0)));
    assert_eq!(lookup(&state, "steps.a.b.c"), Some(&Value::Number(2.0)));
    assert_eq!(lookup(&state, "steps.fetch.missing"), None);
}
