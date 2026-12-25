use super::{BEAT, BEATS, Heard, Stream};
use crate::people::Person;
use crate::showing::Showing;
use access::Role;
use json::Value;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

#[test]
fn a_beat_the_page_can_hear_goes_out_in_time_even_while_events_wait() {
    let (sender, events) = channel();
    let person = Person {
        id: "ana".to_string(),
        name: "ana".to_string(),
        role: Role::Admin,
        alone: false,
    };
    let mut stream = Stream {
        person,
        showing: Showing::asked(""),
        events,
        beat: Instant::now(),
        opened: true,
        brief: false,
        task: String::new(),
        whole: None,
        first: None,
    };
    let next = |stream: &mut Stream| match stream.next(Duration::from_millis(1)) {
        Heard::Said(text) => text,
        _ => String::new(),
    };
    assert_eq!(next(&mut stream), "");
    sender.send(Arc::new(Value::Null)).unwrap();
    stream.beat = Instant::now().checked_sub(BEAT).unwrap();
    assert_eq!(next(&mut stream), BEATS);
    assert!(BEATS.starts_with("event:beat\ndata:{"));
    assert_ne!(next(&mut stream), BEATS);
}
