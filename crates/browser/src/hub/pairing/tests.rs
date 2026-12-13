use crate::hub::Hub;
use crate::hub::tests::{info, sent};
use crate::value::{text, whole};
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn pairing_picks_the_browser_that_connects_and_renames_it() {
    let hub = Hub::default();
    let (outbox, inbox) = channel();
    hub.link(info("a"), outbox);
    let answering = hub.clone();
    let worker = std::thread::spawn(move || {
        let asked = sent(&inbox);
        assert_eq!(text(&asked, "type"), "pair");
        answering.paired(whole(&asked, "id").unwrap(), "a", "Work laptop");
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
