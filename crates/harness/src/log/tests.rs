use super::Log;
use testkit::{Shelf, said};

#[test]
fn messages_are_appended_and_come_back_in_order() {
    let shelf = Shelf::default();
    let log = Log { store: &shelf };
    log.append("0001-a", &[said("first question\nmore")])
        .unwrap();
    log.append("0001-a", &[said("second")]).unwrap();
    log.append("0002-b", &[said("newer")]).unwrap();
    log.place("0001-a", "/work").unwrap();
    log.place("0002-b", "/work").unwrap();
    assert_eq!(log.load("0001-a").unwrap().len(), 2);
    let listed = log.list("/work");
    assert_eq!(listed[0].id, "0002-b");
    assert_eq!(listed[1].title, "first question");
    log.title("0001-a", "Kiro sign-in\n").unwrap();
    assert_eq!(log.list("/work")[1].title, "Kiro sign-in");
    assert!(log.title("../x", "t").is_err());
}

#[test]
fn the_conversation_used_last_comes_first_even_when_it_began_earlier() {
    let shelf = Shelf::default();
    let log = Log { store: &shelf };
    log.append("1000-old", &[said("resumed later")]).unwrap();
    log.append("2000-new", &[said("left alone")]).unwrap();
    let call = |at: i64| crate::spend::Call {
        part: "main".to_string(),
        model: "m".to_string(),
        at,
        took: 0,
        usage: sdk::Usage::default(),
        cost: None,
        task: None,
    };
    log.spent("1000-old", &call(3000)).unwrap();
    log.place("1000-old", "/work").unwrap();
    log.place("2000-new", "/work").unwrap();
    let listed = log.list("/work");
    assert_eq!(listed[0].id, "1000-old");
    assert_eq!(listed[0].touched, 3000);
    assert_eq!(listed[1].touched, 2000);
}

#[test]
fn only_the_conversations_begun_in_the_folder_are_listed_there() {
    let shelf = Shelf::default();
    let log = Log { store: &shelf };
    log.append("0001-a", &[said("here")]).unwrap();
    log.append("0002-b", &[said("elsewhere")]).unwrap();
    log.append("0003-c", &[said("nowhere known")]).unwrap();
    log.place("0001-a", "/work").unwrap();
    log.place("0001-a", "/work").unwrap();
    log.place("0002-b", "/other").unwrap();
    let ids = |root: &str| {
        log.list(root)
            .into_iter()
            .map(|each| each.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("/work"), vec!["0001-a".to_string()]);
    assert_eq!(ids("/other"), vec!["0002-b".to_string()]);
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
    assert!(log.load("../config").is_err());
    assert!(log.append("a/b", &[]).is_err());
    assert!(log.load("").is_err());
}
