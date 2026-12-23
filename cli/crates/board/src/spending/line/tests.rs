use super::{From, Session};
use crate::testing::parsed;

fn taken(lines: &[&str]) -> Session {
    let mut session = Session::default();
    lines.iter().for_each(|line| session.take(line));
    session
}

#[test]
fn calls_of_the_same_quarter_model_and_account_are_one_figure() {
    let session = taken(&[
        r#"{"record":"place","root":"/w"}"#,
        r#"{"model":"a:m","at":1000,"input":2,"cache_read":3,"cache_write":4,"output":1,"cost":0.5,"from":"own","by":"ana"}"#,
        r#"{"model":"a:m","at":2000,"input":10,"credits":1.5,"from":"own","by":"ana"}"#,
        r#"{"record":"turn","at":9,"cost":7}"#,
        "{cut",
    ]);
    assert_eq!(session.root, "/w");
    let [(key, sum)] = session.used.iter().collect::<Vec<_>>()[..] else {
        panic!("{session:?}");
    };
    assert_eq!((key.at, key.from, key.by.as_str()), (0, From::Own, "ana"));
    assert_eq!((sum.calls, sum.unpriced, sum.tokens), (2, 1, 20.0));
    assert_eq!((sum.cost, sum.credits), (Some(0.5), Some(1.5)));
}

#[test]
fn a_call_with_no_known_price_has_no_cost_and_never_a_zero_one() {
    let session = taken(&[r#"{"model":"a:m","at":1000,"input":2}"#]);
    let sum = session.used.values().next().unwrap();
    assert_eq!((sum.cost, sum.unpriced), (None, 1));
}

#[test]
fn a_session_only_the_card_remembers_counts_when_its_name_says_it_began() {
    let kept = parsed(r#"{"id":"1797974711951-V0","input":1192,"output":8,"cost":0.0002}"#);
    let session = Session::told(&kept).unwrap();
    let (key, sum) = session.used.iter().next().unwrap();
    assert!(key.at <= 1_797_974_711_951 && key.at > 1_797_973_000_000);
    assert_eq!((key.model.as_str(), key.from), ("", From::Unknown));
    assert_eq!((sum.tokens, sum.cost), (1200.0, Some(0.0002)));
    assert!(Session::told(&parsed(r#"{"id":"title","input":1}"#)).is_none());
}
