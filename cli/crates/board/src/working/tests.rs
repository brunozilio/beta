use super::working;
use crate::store::{Listeners, Store};
use crate::testing::Scratch;

const CARDS: &str = r#"[
{"id":"runs","state":"idle"},
{"id":"asks","state":"idle"},
{"id":"plans","state":"idle"},
{"id":"reads","state":"idle"},
{"id":"rests","state":"idle"}]"#;

fn item(ask: &str) -> json::Value {
    let line = format!(r#"[{{"kind":"ask","ask":"{ask}","status":"pending"}}]"#);
    json::parse(&line).unwrap()
}

#[test]
fn a_card_counts_while_its_agent_works_or_asks_and_not_while_it_waits_for_a_person_alone() {
    let folder = Scratch::new("working");
    folder.write("cards.json", CARDS);
    let (store, _writer) = Store::open(&folder.0, None, Listeners::default()).unwrap();
    assert_eq!(working(&store, |_| false, |_| false), 0);
    store.edit("plans", |card| {
        card.say("state", "waiting");
        card.say("planState", "pending");
        card.set("items", item("review"));
    });
    assert_eq!(working(&store, |_| false, |_| false), 0);
    store.edit("runs", |card| card.say("state", "running"));
    assert_eq!(working(&store, |_| false, |_| false), 1);
    for ask in ["permission", "question"] {
        store.edit("asks", |card| {
            card.say("state", "waiting");
            card.set("items", item(ask));
        });
        assert_eq!(working(&store, |_| false, |_| false), 2, "{ask}");
    }
    let opinion = json::parse(r#"{"state":"running"}"#).unwrap();
    store.edit("reads", |card| card.set("opinion", opinion));
    assert_eq!(working(&store, |_| false, |_| false), 3);
    store.close();
}
