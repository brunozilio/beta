use super::{LOOP, ROUNDS, mirrored, rounds, sent, stops, told, wanted};
use crate::card::{Card, spoken};
use crate::people::Person;
use crate::testing::parsed;
use crate::value::{list, text, whole};
use access::Role;

const DIFF: &str = "diff --git a/a.ts b/a.ts\n@@ -1,1 +1,3 @@\n one\n+two\n+three\n";

fn read(card: &mut Card, id: &str) {
    let opinion = format!(
        r#"{{"id":"{id}","state":"done","model":"b:one","print":"p","left":1,"skipped":["big.ts"],"findings":[{{"id":"f","state":"open"}}]}}"#
    );
    card.set("opinion", parsed(&opinion));
    told(card, DIFF);
}

fn person() -> Person {
    Person {
        id: "ana".to_string(),
        role: Role::Operator,
        ..Person::server()
    }
}

#[test]
fn each_reading_is_kept_in_the_conversation_and_follows_its_own_findings_only() {
    let mut card = Card::blank("c", Vec::new());
    read(&mut card, "o1");
    read(&mut card, "o2");
    let opinion = r#"{"id":"o2","state":"done","findings":[{"id":"f","state":"ignored"}]}"#;
    card.set("opinion", parsed(opinion));
    mirrored(&mut card);
    let state = |at: usize| text(&list(&card.items()[at], "findings")[0], "state").to_string();
    assert_eq!((state(0).as_str(), state(1).as_str()), ("open", "ignored"));
}

#[test]
fn three_rounds_send_every_point_three_more_the_serious_ones_and_a_person_starts_it_over() {
    let mut card = Card::blank("c", Vec::new());
    let sends = |card: &Card| {
        let point = |fields: &str| wanted(card)(&parsed(fields));
        let serious = point(r#"{"serious":true}"#) && point("{}");
        (serious, point(r#"{"serious":false}"#))
    };
    for round in 0..LOOP {
        assert!(!stops(&mut card));
        assert_eq!(sends(&card), (true, round < ROUNDS));
        read(&mut card, &format!("o{round}"));
        sent(&mut card, &Person::server());
    }
    let mut spoke = card.clone();
    spoke.push(spoken("user", "Try another way"));
    assert_eq!(rounds(&spoke), 0);
    read(&mut card, "last");
    assert!(stops(&mut card));
    assert_eq!(whole(card.items().last().unwrap(), "stopped"), Some(6));
    sent(&mut card, &person());
    assert!(!stops(&mut card));
}

fn found(card: &mut Card, id: &str, points: &[(&str, &str, u8, &str)]) -> Vec<String> {
    let points: Vec<String> = points
        .iter()
        .map(|(title, state, line, code)| {
            format!(r#"{{"id":"{title}","title":"{title}","state":"{state}","path":"a.ts","side":"new","line":{line},"code":"{code}"}}"#)
        })
        .collect();
    let opinion = format!(
        r#"{{"id":"{id}","state":"done","findings":[{}]}}"#,
        points.join(",")
    );
    card.set("opinion", parsed(&opinion));
    told(card, DIFF);
    let kept = list(card.0.get("opinion").unwrap(), "findings");
    assert_eq!(kept, list(card.items().last().unwrap(), "findings"));
    kept.iter()
        .map(|each| text(each, "title").to_string())
        .collect()
}

#[test]
fn a_point_left_for_the_person_goes_on_to_the_next_reading_until_it_is_settled_or_its_code_goes() {
    let mut card = Card::blank("c", Vec::new());
    let points = [
        ("sent", "sent", 2, "two"),
        ("away", "ignored", 2, "two"),
        ("gone", "open", 2, "old"),
        ("left", "open", 3, "three"),
    ];
    assert_eq!(found(&mut card, "o1", &points).len(), 4);
    let fresh = [("fresh", "open", 2, "two")];
    assert_eq!(found(&mut card, "o2", &fresh), ["fresh", "left"]);
    let again = [("said anew", "open", 3, "three")];
    assert_eq!(found(&mut card, "o3", &again), ["said anew", "fresh"]);
}
