use super::*;
use json::Value;

fn retry(jitter: f64) -> Retry {
    Retry {
        max_attempts: 5,
        initial: 100,
        factor: 2.0,
        max: 1_000,
        jitter,
    }
}

fn policy(text: &str) -> Result<Policy, String> {
    Policy::from_json(&json::parse(text).unwrap())
}

#[test]
fn the_default_policy_tries_once_with_no_bounds() {
    let policy = Policy::default();
    assert_eq!(policy.retry.max_attempts, 1);
    assert!(!policy.retry.allows(1));
    assert_eq!(policy.start_to_close, None);
    assert_eq!(policy.breaker, None);
}

#[test]
fn allows_another_attempt_until_the_maximum() {
    let retry = retry(0.0);
    assert!(retry.allows(4));
    assert!(!retry.allows(5));
}

#[test]
fn the_delay_grows_by_the_factor_and_stops_at_the_maximum() {
    let retry = retry(0.0);
    assert_eq!(retry.delay(1, 0.3), 100);
    assert_eq!(retry.delay(2, 0.3), 200);
    assert_eq!(retry.delay(4, 0.3), 800);
    assert_eq!(retry.delay(5, 0.3), 1_000);
    assert_eq!(retry.delay(u32::MAX, 0.3), 1_000);
}

#[test]
fn jitter_spreads_the_delay_by_the_draw_within_the_maximum() {
    let retry = retry(0.5);
    assert_eq!(retry.delay(1, 0.0), 50);
    assert_eq!(retry.delay(1, 0.5), 100);
    assert_eq!(retry.delay(1, 1.0), 150);
    assert_eq!(retry.delay(5, 1.0), 1_000);
    assert_eq!(retry.delay(1, f64::NAN), 100);
    assert_eq!(retry.delay(1, 7.0), 150);
}

#[test]
fn a_breaker_opens_after_its_failures_in_a_row_and_admits_after_the_cooldown() {
    let breaker = Breaker {
        key: "stripe".to_string(),
        failures: 2,
        cooldown: 1_000,
    };
    let once = breaker.after(&Tally::default(), false, 10);
    assert_eq!(
        once,
        Tally {
            failures: 1,
            opened: None
        }
    );
    assert!(breaker.admits(&once, 10));
    let twice = breaker.after(&once, false, 20);
    assert_eq!(twice.opened, Some(20));
    assert!(!breaker.admits(&twice, 1_019));
    assert!(breaker.admits(&twice, 1_020));
    let again = breaker.after(&twice, false, 1_020);
    assert_eq!(again.opened, Some(1_020));
    assert_eq!(breaker.after(&again, true, 1_030), Tally::default());
}

#[test]
fn reads_a_whole_policy_with_spoken_durations() {
    let read = policy(
        r#"{"retry":{"max_attempts":3,"initial":"1s","factor":3,"max":"1m","jitter":0.2},
            "start_to_close":"30s","schedule_to_close":300000,
            "breaker":{"key":"stripe","failures":5,"cooldown":"2m"}}"#,
    )
    .unwrap();
    assert_eq!(read.retry.max_attempts, 3);
    assert_eq!(read.retry.initial, 1_000);
    assert_eq!(read.retry.max, 60_000);
    assert_eq!(read.start_to_close, Some(30_000));
    assert_eq!(read.schedule_to_close, Some(300_000));
    assert_eq!(read.breaker.as_ref().unwrap().cooldown, 120_000);
}

#[test]
fn fills_what_a_retry_leaves_out_with_the_defaults() {
    let read = policy(r#"{"retry":{"max_attempts":4}}"#).unwrap();
    assert_eq!(
        read.retry,
        Retry {
            max_attempts: 4,
            ..Retry::default()
        }
    );
    assert_eq!(policy("{}").unwrap(), Policy::default());
}

#[test]
fn writes_a_policy_that_reads_back_the_same() {
    let written = Policy {
        retry: retry(0.25),
        start_to_close: Some(5),
        schedule_to_close: None,
        breaker: Some(Breaker {
            key: "k".to_string(),
            failures: 1,
            cooldown: 9,
        }),
    };
    assert_eq!(Policy::from_json(&written.to_json()).unwrap(), written);
    let text = Policy::default().to_json().to_json();
    assert_eq!(policy(&text).unwrap(), Policy::default());
}

#[test]
fn refuses_a_policy_that_cannot_work() {
    let wrong = [
        (r#"{"retry":{"max_attempts":0}}"#, "at least 1"),
        (r#"{"retry":{"factor":0.5}}"#, "never shrink"),
        (r#"{"retry":{"jitter":2}}"#, "between 0 and 1"),
        (r#"{"retry":{"initial":"2m","max":"1m"}}"#, "not be longer"),
        (r#"{"start_to_close":0}"#, "longer than 0"),
        (
            r#"{"breaker":{"key":"k","failures":0,"cooldown":1}}"#,
            "at least 1",
        ),
        (
            r#"{"breaker":{"key":"k","failures":1}}"#,
            "needs \"cooldown\"",
        ),
        (
            r#"{"breaker":{"key":"","failures":1,"cooldown":1}}"#,
            "empty",
        ),
        (r#"{"retry":{"tries":3}}"#, "unknown field \"tries\""),
        (r#"{"timeout":"1s"}"#, "unknown field"),
        (r#"{"retry":[]}"#, "policy.retry must be a JSON object"),
        (r#"{"start_to_close":"forever"}"#, "policy.start_to_close"),
        (r#"{"retry":{"factor":"two"}}"#, "must be a number"),
    ];
    for (text, expected) in wrong {
        let error = policy(text).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
    assert!(Policy::from_json(&Value::Null).is_err());
}
