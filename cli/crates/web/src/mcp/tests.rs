use super::{AT_ONCE, Calls};

#[test]
fn a_connection_has_a_few_calls_at_once_and_gets_its_place_back() {
    let calls = Calls::default();
    let turns: Vec<_> = (0..AT_ONCE).map(|_| calls.begin("a").unwrap()).collect();
    assert!(calls.begin("a").is_none());
    assert!(calls.begin("b").is_some());
    drop(turns);
    assert!(calls.begin("a").is_some());
    assert!(calls.0.lock().unwrap().is_empty());
}
