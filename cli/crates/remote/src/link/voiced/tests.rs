use crate::link::Link;
use crate::value::{text, whole};
use json::Value;
use std::sync::mpsc::channel;

#[test]
fn the_voice_and_what_it_says_go_only_to_the_terminal_that_speaks() {
    let link = Link::default();
    let (outbox, inbox) = channel();
    link.state().outbox = Some(outbox);
    link.voice_to(7, "pm_santa");
    link.spoken_to(7, "text", "Oi.");
    link.voice_to(7, "");
    let sent: Vec<Value> = inbox.try_iter().map(|l| json::parse(&l).unwrap()).collect();
    let body = |at: usize| sent[at].get("body").unwrap().clone();
    assert!(sent.iter().all(|each| whole(each, "to") == Some(7)));
    assert_eq!(text(&body(0), "type"), "voice");
    assert_eq!(text(&body(0), "name"), "pm_santa");
    assert_eq!(text(&body(1), "kind"), "text");
    assert_eq!(text(&body(1), "text"), "Oi.");
    assert_eq!(text(&body(2), "name"), "");
}
