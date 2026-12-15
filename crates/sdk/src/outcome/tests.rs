use super::*;

fn round(outcome: Outcome) {
    let text = outcome.to_json().to_json();
    assert_eq!(
        Outcome::from_json(&json::parse(&text).unwrap()).unwrap(),
        outcome
    );
}

#[test]
fn reads_back_every_outcome_it_writes() {
    round(Outcome::Completed(json::parse(r#"{"ok":true}"#).unwrap()));
    round(Outcome::Completed(Value::Null));
    round(Outcome::Failed(Failure::fatal("no")));
    round(Outcome::Cancelled);
    round(Outcome::Parked {
        wake: Some(1_700_000_000_000),
        signals: vec!["approved".to_string()],
    });
    round(Outcome::Parked {
        wake: None,
        signals: Vec::new(),
    });
}

#[test]
fn refuses_a_malformed_outcome() {
    let wrong = [
        (
            r#"{"status":"done"}"#,
            "completed, failed, cancelled or parked",
        ),
        (r#"{"status":"completed"}"#, "needs \"output\""),
        (r#"{"status":"failed"}"#, "needs \"failure\""),
        (
            r#"{"status":"cancelled","output":1}"#,
            "unknown field \"output\"",
        ),
        (r#"{"status":"parked","wake":"soon"}"#, "must be a number"),
        (r#"{"status":"parked","signals":[1]}"#, "signals[0]"),
        (r#"{"output":1}"#, "needs \"status\""),
        (r#"[]"#, "JSON object"),
    ];
    for (text, expected) in wrong {
        let error = Outcome::from_json(&json::parse(text).unwrap()).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}
