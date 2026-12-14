use super::Log;
use testkit::Shelf;

#[test]
fn the_place_a_conversation_began_is_kept_once_and_read_back() {
    let shelf = Shelf::default();
    let log = Log { store: &shelf };
    log.place("0001-a", "/work").unwrap();
    log.place("0001-a", "/work").unwrap();
    assert_eq!(log.placed("0001-a").as_deref(), Some("/work"));
    assert_eq!(log.records("0001-a").len(), 1);
    assert!(log.spending("0001-a").is_empty());
}

#[test]
fn records_beside_the_calls_are_kept_apart_from_them() {
    let shelf = Shelf::default();
    let log = Log { store: &shelf };
    let turn = crate::metrics::turn_json(&crate::metrics::Turn::default());
    log.note("0001-a", &turn).unwrap();
    assert!(log.spending("0001-a").is_empty());
    assert_eq!(log.records("0001-a"), vec![turn]);
    assert!(log.note("../x", &json::Value::Null).is_err());
}

#[test]
fn an_id_that_could_leave_the_folder_is_refused() {
    let shelf = Shelf::default();
    let log = Log { store: &shelf };
    assert!(log.note("../config", &json::Value::Null).is_err());
    assert!(log.place("a/b", "/work").is_err());
    assert!(log.records("").is_empty());
}
