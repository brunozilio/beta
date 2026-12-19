use crate::hub::Hub;
use crate::hub::tests::{info, sent};
use crate::value::{text, whole};
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn pairing_picks_the_browser_that_connects_and_renames_it() {
    let hub = Hub::default();
    let (outbox, inbox) = channel();
    let linked = hub.link(info("a"), outbox);
    let answering = hub.clone();
    let worker = std::thread::spawn(move || {
        let asked = sent(&inbox);
        assert_eq!(text(&asked, "type"), "pair");
        answering.paired(whole(&asked, "id").unwrap(), linked, "Work laptop");
        assert_eq!(text(&sent(&inbox), "type"), "pair_ended");
    });
    let paired = hub.pair("s", Duration::from_secs(5));
    worker.join().unwrap();
    assert_eq!(
        paired.map(|browser| browser.name),
        Ok("Work laptop".to_string())
    );
    assert_eq!(hub.chosen("s"), Some("a".to_string()));
}

#[test]
fn a_connection_the_pairing_was_not_sent_to_cannot_answer_it() {
    let hub = Hub::default();
    let (outbox, inbox) = channel();
    let asked_one = hub.link(info("a"), outbox);
    let answering = hub.clone();
    let worker = std::thread::spawn(move || {
        let asked = sent(&inbox);
        let id = whole(&asked, "id").unwrap();
        let (late, _kept) = channel();
        let late = answering.link(info("b"), late);
        answering.paired(id, late, "Intruder");
        answering.paired(id + 100, asked_one, "Wrong pairing");
        assert!(answering.chosen("s").is_none());
        answering.paired(id, asked_one, "Work laptop");
    });
    let paired = hub.pair("s", Duration::from_secs(5));
    worker.join().unwrap();
    assert_eq!(paired.map(|browser| browser.device_id), Ok("a".to_string()));
}
