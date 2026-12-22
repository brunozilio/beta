use super::{Listeners, Store};
use crate::card::Card;
use crate::testing::{Scratch, parsed};
use crate::value::{list, string, text};
use std::time::Duration;

const OLD: &str = r#"[{"id":"a","title":"A","state":"running","column":"planning","planState":"none","items":[{"id":"1","kind":"tool","status":"running"},{"id":"2","kind":"dialog","status":"pending"}],"updatedAt":5,"later":{"x":1}},{"id":"b","title":"B","state":"waiting","planState":"pending","session":"s","allowEdits":true,"items":[],"updatedAt":9}]"#;

fn opened(folder: &Scratch) -> (Store, super::Writer, Listeners) {
    let listeners = Listeners::default();
    let (store, writer) = Store::open(&folder.0, None, listeners.clone()).unwrap();
    (store, writer, listeners)
}

#[test]
fn what_an_older_board_kept_is_read_settled_and_never_loses_a_field() {
    let folder = Scratch::new("store");
    folder.write("cards.json", OLD);
    let (store, writer, _) = opened(&folder);
    let all = store.all();
    assert_eq!((all[0].id(), all[1].id()), ("b", "a"));
    assert!(all[0].is("state", "waiting") && all[0].allows_edits());
    let a = &all[1];
    assert!(a.is("state", "failed") && a.0.get("session").is_some());
    assert_eq!(text(&a.items()[0], "status"), "failed");
    assert_eq!(text(&a.items()[1], "status"), "closed");
    let last = text(a.items().last().unwrap(), "text");
    assert!(last.starts_with("The server stopped"));
    store.change("a", |card| card.say("title", "A2"));
    store.change("a", |card| card.say("column", "working"));
    store.close();
    writer.join().unwrap();
    let (again, ..) = opened(&folder);
    let a = again.get("a").unwrap();
    assert_eq!(a.0.get("later"), Some(&parsed(r#"{"x":1}"#)));
    assert!(a.is("title", "A2") && a.updated() > 9.0);
    let stays = list(&a.0, "stays");
    assert_eq!((stays.len(), text(&stays[0], "column")), (1, "working"));
}

#[test]
fn a_question_the_server_left_unanswered_says_so_instead_of_looking_finished() {
    let folder = Scratch::new("asking");
    let ask = |ask: &str, plan: &str| {
        format!(
            r#"{{"id":"{ask}","state":"waiting","planState":"{plan}","session":"s","items":[{{"kind":"ask","ask":"{ask}","status":"pending"}}]}}"#
        )
    };
    let cards = [
        ask("permission", "none"),
        ask("question", "none"),
        ask("review", "pending"),
    ];
    folder.write("cards.json", &format!("[{}]", cards.join(",")));
    let (store, ..) = opened(&folder);
    for id in ["permission", "question"] {
        let card = store.get(id).unwrap();
        assert!(card.is("state", "failed") && card.is("session", "s"));
        let last = text(card.items().last().unwrap(), "text");
        assert!(last.starts_with("The server stopped"));
    }
    assert!(store.get("review").unwrap().is("state", "waiting"));
}

#[test]
fn a_file_that_cannot_be_read_is_never_written_over() {
    let folder = Scratch::new("broken");
    folder.write("cards.json", "[{");
    assert!(Store::open(&folder.0, None, Listeners::default()).is_err());
    assert_eq!(folder.read("cards.json"), "[{");
}

#[test]
fn every_change_is_told_at_once_and_many_small_ones_together() {
    let folder = Scratch::new("told");
    let (store, _writer, listeners) = opened(&folder);
    let events = listeners.listen();
    let next = || events.recv_timeout(Duration::from_secs(5)).unwrap();
    store.add(Card::blank("c", vec![("title", string("T"))]), true);
    assert_eq!(text(&next(), "title"), "T");
    for letter in ["x", "y", "z"] {
        store.edit("c", |card| card.say("title", letter));
        store.later("c");
    }
    assert_eq!(text(&next(), "title"), "z");
    store.remove("c");
    assert_eq!(next().to_json(), r#"{"id":"c","gone":true}"#);
    assert!(events.recv_timeout(Duration::from_millis(150)).is_err());
}
