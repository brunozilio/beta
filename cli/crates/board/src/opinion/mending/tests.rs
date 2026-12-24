use super::{mirrored, sent, spent, told};
use crate::card::{Card, spoken};
use crate::people::Person;
use crate::testing::parsed;
use crate::value::{list, text};
use access::Role;

fn read(card: &mut Card, id: &str) {
    let opinion = format!(
        r#"{{"id":"{id}","state":"done","model":"b:one","print":"p","left":1,"skipped":["big.ts"],"findings":[{{"id":"f","state":"open"}}]}}"#
    );
    card.set("opinion", parsed(&opinion));
    told(card);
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
fn ten_rounds_alone_are_the_most_until_a_person_steps_in() {
    let mut card = Card::blank("c", Vec::new());
    for round in 0..10 {
        assert!(!spent(&card));
        read(&mut card, &format!("o{round}"));
        sent(&mut card, &Person::server());
    }
    assert!(spent(&card));
    let mut spoke = card.clone();
    spoke.push(spoken("user", "Try another way"));
    assert!(!spent(&spoke));
    read(&mut card, "last");
    assert!(spent(&card));
    sent(&mut card, &person());
    assert!(!spent(&card));
}
