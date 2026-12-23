use super::{earlier, told};
use crate::card::Card;
use crate::testing::parsed;
use crate::threads::model::{Thread, read_all};

fn card(threads: &str) -> Card {
    let mut card = Card::blank("c", Vec::new());
    card.set("threads", parsed(threads));
    card
}

fn thread(id: &str, from: &str, (rev, sent): (u8, u8)) -> String {
    format!(
        r#"{{"id":"{id}","path":"a.ts","side":"new","line":2,"code":"two","comments":[{{"id":"c-{id}","by":{{"id":"ana","name":"Ana"}},"from":"{from}","text":"Two at once"}}],"rev":{rev},"sent":{sent}}}"#
    )
}

fn say(card: &mut Card, id: &str, words: &str) -> bool {
    told(card, &[(id.to_string(), words.to_string())])
}

fn only(card: &Card) -> Thread {
    read_all(&card.0).remove(0)
}

#[test]
fn what_the_agent_fixed_is_answered_and_resolved_and_what_it_kept_stays_open() {
    let mut one = card(&format!("[{}]", thread("t-1", "b:one", (1, 1))));
    assert!(say(&mut one, "t-1", "Fixed: Reads inside the lock"));
    let fixed = only(&one);
    let answer = &fixed.comments[1];
    assert_eq!(
        (answer.from.as_str(), answer.text.as_str()),
        ("agent", "Reads inside the lock")
    );
    assert!(fixed.resolved.is_some() && !fixed.pending());
    assert!(!say(&mut one, "t-1", "fixed: Again"));
    let mut other = card(&format!("[{}]", thread("t-1", "b:one", (1, 1))));
    assert!(say(&mut other, "t-1", "kept: The caller checks it"));
    let kept = only(&other);
    assert_eq!(kept.comments[1].text, "The caller checks it");
    assert!(kept.resolved.is_none() && !kept.pending());
    let told = earlier(&other);
    assert_eq!(told[0].0, "a.ts: Two at once");
    assert_eq!(told[0].1, ["The caller checks it"]);
}

#[test]
fn a_person_s_note_is_answered_and_left_for_them_to_resolve() {
    let mut one = card(&format!("[{}]", thread("t-1", "", (1, 1))));
    assert!(say(&mut one, "t-1", "fixed: Done"));
    assert!(only(&one).resolved.is_none() && !only(&one).pending());
    assert!(earlier(&one).is_empty());
}

#[test]
fn a_comment_written_meanwhile_still_waits_to_be_sent() {
    let mut one = card(&format!("[{}]", thread("t-1", "b:one", (2, 1))));
    assert!(say(&mut one, "t-1", "fixed: Done"));
    assert!(only(&one).pending());
}

#[test]
fn an_answer_to_a_note_never_sent_or_unknown_changes_nothing() {
    let mut one = card(&format!("[{}]", thread("t-1", "b:one", (1, 0))));
    let before = one.clone();
    assert!(!say(&mut one, "t-1", "fixed: Done"));
    assert!(!say(&mut one, "t-2", "fixed: Done"));
    assert!(!say(&mut one, "t-1", "fixed:"));
    assert_eq!(one.0, before.0);
}
