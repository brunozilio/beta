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
fn a_task_kept_with_no_priority_is_medium_as_it_is_read_unless_the_model_is_still_owed() {
    let folder = Scratch::new("ranked");
    let kept = r#"[{"id":"none","priority":"none","updatedAt":5},{"id":"older"},{"id":"low","priority":"low"},{"id":"owed","priority":"","owing":{"title":{"id":"1"}}}]"#;
    folder.write("cards.json", kept);
    let told = |store: &Store| {
        ["none", "older", "low", "owed"].map(|id| {
            let card = store.get(id).unwrap();
            card.text("priority").to_string()
        })
    };
    let wrapped = Some(("console", None));
    let (console, writer) = Store::open(&folder.0, wrapped, Listeners::default()).unwrap();
    assert_eq!(told(&console), ["none", "", "low", ""]);
    console.close();
    writer.join().unwrap();
    let (store, writer, _) = opened(&folder);
    assert_eq!(told(&store), ["medium", "medium", "low", ""]);
    assert_eq!(store.get("none").unwrap().updated().to_string(), "5");
    store.close();
    writer.join().unwrap();
    assert!(!folder.read("cards.json").contains(r#""priority":"none""#));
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

fn saved(folder: &Scratch, words: &str) -> bool {
    let changed = folder.0.join("cards.changed");
    let files = std::fs::read_dir(changed).into_iter().flatten().flatten();
    let texts = files.filter_map(|file| std::fs::read_to_string(file.path()).ok());
    texts.into_iter().any(|text| text.contains(words))
}

fn waited(ready: impl Fn() -> bool) {
    let start = std::time::Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_change_writes_its_task_alone_and_survives_a_server_cut_off() {
    let folder = Scratch::new("store-alone");
    let (store, _writer, _) = opened(&folder);
    for id in ["a", "b"] {
        store.add(Card::blank(id, vec![("title", string(id))]), true);
    }
    store.save().unwrap();
    let whole = folder.read("cards.json");
    store.edit("a", |card| card.say("title", "quiet"));
    store.change("b", |card| card.say("title", "told"));
    waited(|| saved(&folder, "quiet") && saved(&folder, "told"));
    assert_eq!(folder.read("cards.json"), whole);
    let (again, ..) = opened(&folder);
    assert!(again.get("a").unwrap().is("title", "quiet"));
    assert!(again.get("b").unwrap().is("title", "told"));
}

#[test]
fn a_task_removed_does_not_come_back_from_what_was_written_alone() {
    let folder = Scratch::new("store-removed");
    let (store, _writer, _) = opened(&folder);
    for id in ["a", "b"] {
        store.add(Card::blank(id, vec![("title", string(id))]), true);
    }
    store.save().unwrap();
    store.change("a", |card| card.say("title", "last words"));
    waited(|| saved(&folder, "last words"));
    store.remove("a");
    waited(|| !folder.read("cards.json").contains(r#""id":"a""#));
    let (again, ..) = opened(&folder);
    assert!(again.get("a").is_none() && again.get("b").is_some());
}
