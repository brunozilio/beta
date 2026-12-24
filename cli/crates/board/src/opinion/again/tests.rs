use super::*;
use crate::people::Person;
use crate::testing::parsed;

fn card(more: &str) -> Card {
    let opinion = r#"{"id":"o","state":"running","model":"b:one","print":"p","review":true}"#;
    Card(parsed(&format!(
        r#"{{"id":"c","state":"idle","column":"review","gate":{{"print":"p","read":"p"}},"trees":[{{"path":"/w","pull":{{"state":"OPEN"}}}}],"opinion":{opinion}{more}}}"#
    )))
}

fn reading(alone: bool, tries: usize) -> Reading {
    Reading {
        id: "o".to_string(),
        model: "b:one".to_string(),
        by: Person::server(),
        alone,
        tries,
        diff: String::new(),
        parts: Vec::new(),
    }
}

fn busy(passing: bool) -> Unread {
    let mut unread = Unread::from("Too many requests".to_string());
    unread.passing = passing;
    unread
}

fn again(card: &Card) -> Option<Value> {
    card.0.get(KEY).and_then(|held| held.get(AGAIN)).cloned()
}

fn late(card: &mut Card) {
    let held = within(&mut card.0, KEY).and_then(|held| within(held, AGAIN));
    set(held.unwrap(), AT, figure(1));
}

fn waiting(tries: usize) -> Card {
    let mut card = card("");
    missed(&mut card, &reading(true, tries), &busy(true));
    late(&mut card);
    card
}

#[test]
fn the_tries_wait_two_five_and_ten_minutes_and_the_last_schedules_nothing() {
    for (tries, wait) in [120_000, 300_000, 600_000].into_iter().enumerate() {
        let mut card = card("");
        let before = now();
        missed(&mut card, &reading(true, tries), &busy(true));
        let again = again(&card).unwrap();
        let at = u64::try_from(whole(&again, AT).unwrap()).unwrap();
        assert!((before + wait..=now() + wait).contains(&at));
        assert_eq!(whole(&again, TRIES), Some(tries as i64 + 1));
    }
    let mut card = card("");
    missed(&mut card, &reading(true, 3), &busy(true));
    assert_eq!((state(&card), again(&card)), ("failed", None));
}

#[test]
fn a_lasting_failure_and_a_reading_a_person_asked_for_schedule_nothing() {
    for (alone, passing) in [(true, false), (false, true)] {
        let mut card = card("");
        missed(&mut card, &reading(alone, 0), &busy(passing));
        assert_eq!((state(&card), again(&card)), ("failed", None));
        let held = card.0.get(KEY).unwrap();
        assert_eq!(text(held, "error"), "Too many requests");
        assert_eq!(held.get("review"), Some(&Value::Bool(true)));
    }
}

#[test]
fn a_reading_is_due_only_in_a_resting_task_still_in_review_that_nobody_finished() {
    let now = now();
    let due = |change: &dyn Fn(&mut Card)| {
        let mut card = waiting(0);
        change(&mut card);
        owed(&card, now).is_some()
    };
    assert!(due(&|_| ()));
    assert!(!due(&|card| card.say("state", "running")));
    assert!(!due(&|card| card.say("column", "done")));
    assert!(!due(&|card| tell(card, "done", "p")));
    assert!(!due(&|card| card.set(KEY, Value::Null)));
    assert!(!due(&|card| owe(card, READING, parsed("{}"))));
    let mut early = card("");
    missed(&mut early, &reading(true, 0), &busy(true));
    assert!(owed(&early, now).is_none());
}

#[test]
fn what_is_owed_names_the_failure_it_answers_and_is_taken_once() {
    let mut card = waiting(1);
    let now = now();
    assert!(takes(&mut card, now));
    assert!(!takes(&mut card, now));
    assert_eq!(crate::reviewing::told(&card, SEEN), "p");
    let step = crate::owing::step(&card, READING).unwrap();
    assert_eq!((tried(&step), text(&step, PRINT)), (2, "p"));
    assert_eq!(tried(&parsed("{}")), 0);
    let mut newer = Card(card.0.clone());
    set(within(&mut newer.0, KEY).unwrap(), "id", string("newer"));
    assert!(answers(&card, &step) && !answers(&newer, &step));
    lapsed(&mut newer, &step);
    lapsed(&mut card, &step);
    assert!(again(&newer).is_some() && again(&card).is_none());
}
