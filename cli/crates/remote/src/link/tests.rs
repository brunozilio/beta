use super::*;
use crate::roles::Role;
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

fn impostor(
    home: &std::path::Path,
    answer: &'static str,
    connections: usize,
) -> (u16, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = listener.local_addr().unwrap().port();
    crate::files::write_ports(home, crate::files::Ports { phone: 0, agent }).unwrap();
    let heard = std::thread::spawn(move || {
        let mut heard = Vec::new();
        for _ in 0..connections {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            heard.push(line.clone());
            writeln!(socket, "{answer}").unwrap();
            line.clear();
            socket
                .set_read_timeout(Some(std::time::Duration::from_millis(300)))
                .unwrap();
            if reader.read_line(&mut line).is_ok() && !line.is_empty() {
                heard.push(line);
            }
        }
        heard
    });
    (agent, heard)
}

fn scratch_home(name: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("remote-link-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn keys_of(home: &std::path::Path) -> Vec<String> {
    let mut keys = vec![crate::files::key(home).unwrap()];
    keys.extend([Role::Control, Role::Session, Role::Viewer].map(|role| role.held(home).unwrap()));
    keys
}

#[test]
fn a_daemon_of_an_older_build_gets_no_key_and_is_said_to_need_a_restart() {
    let home = scratch_home("older");
    let (_, heard) = impostor(&home, r#"{"type":"error","text":"wrong remote key"}"#, 2);
    let started = std::time::Instant::now();
    let probed = client::probe(&home);
    assert_eq!(probed, Err(proved::unproven()));
    assert!(probed.unwrap_err().contains("daemon run"));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(crate::process::ensure(&home), Err(proved::unproven()));
    let heard = heard.join().unwrap().join("");
    assert!(heard.contains("challenge"));
    for key in keys_of(&home) {
        assert!(!heard.contains(&key), "a key reached the listener");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_listener_that_cannot_prove_the_secret_gets_no_key_and_no_session_trusts_it() {
    let home = scratch_home("impostor");
    let fake = r#"{"type":"proof","proof":"00","nonce":"0000000000000000000000000000000000000000000000000000000000000000"}"#;
    let (_, heard) = impostor(&home, fake, 1);
    let link = Link::default();
    let joining = client::Joining {
        home: &home,
        session: "s1",
        origin: Origin::Terminal,
        ticket: None,
    };
    let joined = link.connect(&joining, Status::default());
    assert_eq!(joined, Err(proved::unproven()));
    assert!(link.state().outbox.is_none());
    let heard = heard.join().unwrap().join("");
    for key in keys_of(&home) {
        assert!(!heard.contains(&key), "a key reached the listener");
    }
    assert!(!heard.contains("register"));
    let _ = std::fs::remove_dir_all(&home);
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
