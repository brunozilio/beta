use super::*;
use crate::value::{text, whole};
use std::sync::mpsc::{Receiver, channel};

fn linked(headless: bool) -> (Link, Receiver<String>, Arc<Mutex<Vec<Phone>>>) {
    let link = Link::default();
    let (outbox, inbox) = channel();
    {
        let mut state = link.state();
        state.outbox = Some(outbox);
        state.headless = headless;
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    link.watch(Arc::new(move |event| kept.lock().unwrap().push(event)));
    (link, inbox, seen)
}

fn lines(inbox: &Receiver<String>) -> Vec<Value> {
    inbox
        .try_iter()
        .filter_map(|line| json::parse(&line).ok())
        .collect()
}

fn taken(seen: &Mutex<Vec<Phone>>) -> Vec<Phone> {
    std::mem::take(&mut *seen.lock().unwrap())
}

#[test]
fn a_joining_phone_brings_its_size_and_a_second_join_only_resizes() {
    let (link, _inbox, seen) = linked(false);
    link.receive(r#"{"type":"join","phone":7,"columns":56,"rows":41}"#);
    link.receive(r#"{"type":"join","phone":7,"columns":60,"rows":41}"#);
    link.receive(r#"{"type":"join","phone":8}"#);
    assert_eq!(
        taken(&seen),
        [
            Phone::Joined {
                phone: 7,
                seat: None,
                columns: 56,
                rows: 41
            },
            Phone::Resized {
                phone: 7,
                columns: 60,
                rows: 41
            },
            Phone::Joined {
                phone: 8,
                seat: None,
                columns: 60,
                rows: 30
            },
        ]
    );
    assert_eq!(link.watchers(), 2);
}

#[test]
fn sizes_are_kept_within_what_a_screen_can_show() {
    let (link, _inbox, seen) = linked(false);
    link.receive(r#"{"type":"join","phone":1,"columns":3,"rows":100000}"#);
    assert_eq!(
        taken(&seen),
        [Phone::Joined {
            phone: 1,
            seat: None,
            columns: 20,
            rows: 200
        }]
    );
}

#[test]
fn keys_count_only_from_a_phone_that_joined_and_never_empty() {
    let (link, _inbox, seen) = linked(false);
    link.receive(r#"{"type":"in","phone":3,"body":{"type":"keys","data":"x"}}"#);
    link.receive(r#"{"type":"join","phone":3,"columns":40,"rows":20}"#);
    taken(&seen);
    link.receive(r#"{"type":"in","phone":3,"body":{"type":"keys","data":""}}"#);
    link.receive(r#"{"type":"in","phone":3,"body":{"type":"keys","data":"ls\r"}}"#);
    link.receive(r#"{"type":"in","phone":3,"body":{"type":"size","columns":44,"rows":22}}"#);
    assert_eq!(
        taken(&seen),
        [
            Phone::Typed {
                phone: 3,
                keys: "ls\r".to_string()
            },
            Phone::Resized {
                phone: 3,
                columns: 44,
                rows: 22
            },
        ]
    );
}

#[test]
fn a_frame_goes_only_to_the_phone_it_was_drawn_for() {
    let (link, inbox, _seen) = linked(false);
    link.screen(4, "\u{1b}[1;1Hhi");
    let sent = lines(&inbox).pop().unwrap();
    assert_eq!(crate::value::kind(&sent), "out");
    assert_eq!(crate::value::whole(&sent, "to"), Some(4));
    let body = sent.get("body").unwrap();
    assert_eq!(crate::value::kind(body), "screen");
    assert_eq!(crate::value::text(body, "data"), "\u{1b}[1;1Hhi");
}

#[test]
fn the_list_shows_waiting_before_working_before_idle() {
    let (link, inbox, _seen) = linked(false);
    let state = |inbox: &Receiver<String>| {
        let last = lines(inbox).pop().unwrap();
        crate::value::text(&last, "state").to_string()
    };
    link.busy(true);
    assert_eq!(state(&inbox), "working");
    link.waiting(true);
    assert_eq!(state(&inbox), "waiting");
    link.waiting(false);
    link.busy(false);
    assert_eq!(state(&inbox), "idle");
}

#[test]
fn leaving_ending_and_unlinking_are_told() {
    let (link, inbox, seen) = linked(true);
    link.receive(r#"{"type":"join","phone":1,"columns":40,"rows":20}"#);
    link.receive(r#"{"type":"join","phone":2,"columns":40,"rows":20}"#);
    link.receive(r#"{"type":"leave","phone":1}"#);
    link.receive(r#"{"type":"leave","phone":1}"#);
    taken(&seen);
    assert!(!link.ended());
    link.receive(r#"{"type":"end"}"#);
    assert!(link.ended());
    link.unlink();
    assert_eq!(taken(&seen), [Phone::Left { phone: 2 }]);
    assert!(!link.linked());
    assert!(inbox.try_iter().any(|line| line == CLOSE));
}

#[test]
fn back_goes_to_one_phone_and_release_asks_the_daemon_to_close_the_phones() {
    let (link, inbox, _seen) = linked(false);
    link.back(7);
    link.release();
    let sent = lines(&inbox);
    assert_eq!(text(&sent[0], "type"), "out");
    assert_eq!(whole(&sent[0], "to"), Some(7));
    assert_eq!(text(sent[0].get("body").unwrap(), "type"), "back");
    assert_eq!(text(&sent[1], "type"), "release");
}

#[test]
fn a_reply_from_the_sessions_list_is_heard_as_text_to_run() {
    let (link, _inbox, seen) = linked(false);
    let by = crate::audit::By::owner("phone");
    let line = format!(
        r#"{{"type":"say","text":"yes, go on","by":{}}}"#,
        by.value().to_json()
    );
    link.receive(&line);
    link.receive(r#"{"type":"say","text":""}"#);
    assert_eq!(
        taken(&seen),
        [Phone::Said {
            text: "yes, go on".into(),
            by: Some(by)
        }]
    );
}

fn older_daemon(home: &std::path::Path) -> std::thread::JoinHandle<Vec<String>> {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = listener.local_addr().unwrap().port();
    crate::files::write_ports(home, crate::files::Ports { phone: 0, agent }).unwrap();
    let known = crate::files::key(home).unwrap();
    std::thread::spawn(move || {
        let mut taken = Vec::new();
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut line = String::new();
            let reading = socket.try_clone().unwrap();
            BufReader::new(reading).read_line(&mut line).unwrap();
            let hello = json::parse(line.trim()).unwrap();
            let kind = crate::value::kind(&hello).to_string();
            if crate::value::text(&hello, "key") != known {
                writeln!(socket, r#"{{"type":"error","text":"wrong remote key"}}"#).unwrap();
                continue;
            }
            taken.push(kind.clone());
            match kind.as_str() {
                "ping" => writeln!(socket, r#"{{"type":"pong","built":3}}"#).unwrap(),
                _ => {
                    writeln!(socket, r#"{{"type":"stopping"}}"#).unwrap();
                    break;
                }
            }
        }
        taken
    })
}

#[test]
fn a_daemon_of_an_older_build_is_still_found_and_stopped_with_the_one_key_it_knows() {
    let home = std::env::temp_dir().join(format!("remote-link-older-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let daemon = older_daemon(&home);
    assert_eq!(client::built(&home), Some(3));
    client::stop(&home).unwrap();
    assert_eq!(daemon.join().unwrap(), ["ping", "stop"]);
}

#[test]
fn whoever_joins_is_known_until_they_leave() {
    let (link, _inbox, _seen) = linked(false);
    let by = crate::audit::By::owner("phone");
    let line = format!(
        r#"{{"type":"join","phone":7,"by":{}}}"#,
        by.value().to_json()
    );
    link.receive(&line);
    assert_eq!((link.person(7), link.person(8)), (Some(by), None));
    link.receive(r#"{"type":"leave","phone":7}"#);
    assert_eq!(link.person(7), None);
}
