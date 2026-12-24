use super::*;
use crate::testing::parsed;

fn failed(print: &str) -> Card {
    Card(parsed(&format!(
        r#"{{"id":"c","state":"idle","column":"review","gate":{{"print":"{print}"}},"trees":[{{"path":"/w","pull":{{"state":"OPEN"}}}}],"opinion":{{"id":"o","state":"failed","print":"p"}}}}"#
    )))
}

fn reading(tries: usize) -> Reading {
    Reading {
        id: "again".to_string(),
        model: "b:one".to_string(),
        by: Person::server(),
        alone: true,
        tries,
        diff: String::new(),
        parts: Vec::new(),
    }
}

#[test]
fn a_try_does_not_begin_once_the_gate_tells_other_changes_though_the_failure_is_the_same() {
    let owed = parsed(r#"{"tries":1,"print":"p","failed":"o"}"#);
    let mut moved = failed("newer");
    assert_eq!(starts(&mut moved, &reading(1), &owed), Err(true));
    assert_eq!((named(&moved), state(&moved)), ("o", "failed"));
    let mut same = failed("p");
    assert!(starts(&mut same, &reading(1), &owed).is_ok());
    assert_eq!((named(&same), state(&same)), ("again", "running"));
    let mut first = failed("newer");
    assert!(starts(&mut first, &reading(0), &parsed("{}")).is_ok());
}
