use super::runs;
use crate::voice::Place;

#[test]
fn the_local_model_runs_on_this_computer_unless_the_server_is_chosen() {
    let read = |text: &str| runs(Some(&json::parse(text).unwrap()));
    assert_eq!(runs(None), Place::Here);
    assert_eq!(read(r#"{"runs":"server"}"#), Place::Server);
    assert_eq!(read(r#"{"runs":"local"}"#), Place::Here);
    assert_eq!(read(r#"{"runs":7}"#), Place::Here);
}
