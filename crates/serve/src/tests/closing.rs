use super::{Channel, LISTENS, connect, hello, opening};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

const SEND: &str = "{\"session\":\"s-1\",\"prompt\":\"write it\"}";

#[test]
fn a_send_queued_behind_the_running_turn_does_not_run_once_close_is_asked() {
    let (release, gate) = mpsc::channel();
    let channel = Channel {
        gate: Mutex::new(Some(gate)),
        ..Channel::default()
    };
    let connected = Arc::new(connect(channel));
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    let asked = |params: &'static str, method: &'static str| {
        let connected = Arc::clone(&connected);
        thread::spawn(move || connected.ask(method, params))
    };
    let first = asked(SEND, "session.send");
    while !connected
        .channel
        .heard()
        .iter()
        .any(|line| line.starts_with("hook PreToolUse"))
    {
        thread::sleep(Duration::from_millis(5));
    }
    let queued = asked(SEND, "session.send");
    thread::sleep(Duration::from_millis(50));
    let closed = asked("{\"session\":\"s-1\"}", "session.close");
    thread::sleep(Duration::from_millis(50));
    release.send(()).unwrap();
    assert!(first.join().unwrap().is_ok());
    assert!(queued.join().unwrap().is_err());
    assert!(closed.join().unwrap().is_ok());
    let started = connected.channel.heard();
    let turns = started.iter().filter(|line| *line == "event turn_start");
    assert_eq!(turns.count(), 1, "{started:?}");
}
