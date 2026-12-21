use crate::machine::now;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::{Asked, Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use testkit::Fixed;

fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/agent", "#!/bin/sh\nwhile read -r line; do :; done\n");
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(folder.0.join("bin/agent"), mode).unwrap();
    let log = folder.0.join("acts");
    let noted: crate::Noted = Arc::new(move |person, did, _fields| {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&log)
            .unwrap();
        writeln!(file, "{} {did}", person.id).unwrap();
    });
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment: environment(),
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Fixed),
        noted,
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

fn person(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: true,
    }
}

fn call(board: &Board, who: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let (method, path) = line.split_once(' ').unwrap();
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, who);
    let told = parsed(&String::from_utf8(reply.body).unwrap());
    (reply.status, told)
}

fn at(value: &Value, list: &str, key: &str) -> Option<f64> {
    value.get(list)?.get(key)?.as_f64()
}

#[test]
fn a_viewer_marks_their_own_items_read_and_snoozes_them_and_nobody_else_sees_it() {
    let folder = Scratch::new("inboxing-own");
    let board = opened(&folder);
    let bia = person("bia", Role::Viewer);
    let read = call(
        &board,
        &bia,
        ("POST /api/inbox/read", r#"{"keys":["c:1","c:2"]}"#),
    );
    assert_eq!(read.0, 200, "{}", read.1.to_json());
    assert!(at(&read.1, "read", "c:1").is_some());
    let until = now() + 60_000;
    let body = format!(r#"{{"key":"c:2","until":{until}}}"#);
    let snoozed = call(&board, &bia, ("POST /api/inbox/snooze", &body));
    assert_eq!(snoozed.0, 200, "{}", snoozed.1.to_json());
    let (status, mine) = call(&board, &bia, ("GET /api/inbox", ""));
    assert_eq!(status, 200);
    assert_eq!(mine.get("id").and_then(Value::as_str), Some("bia"));
    assert!(at(&mine, "read", "c:1").is_some());
    assert_eq!(at(&mine, "read", "c:2"), None);
    assert_eq!(at(&mine, "snoozed", "c:2"), Some(until as f64));
    let (_, theirs) = call(&board, &person("cid", Role::Viewer), ("GET /api/inbox", ""));
    assert_eq!(at(&theirs, "read", "c:1"), None);
    let woken = call(
        &board,
        &bia,
        ("POST /api/inbox/snooze", r#"{"key":"c:2","until":null}"#),
    );
    assert_eq!(at(&woken.1, "snoozed", "c:2"), None);
    let again = opened(&folder);
    let (_, kept) = call(&again, &bia, ("GET /api/inbox", ""));
    assert!(at(&kept, "read", "c:1").is_some());
    let acts = fs::read_to_string(folder.0.join("acts")).unwrap();
    assert!(acts.contains("bia inbox read"), "{acts}");
    assert!(acts.contains("bia inbox snooze"), "{acts}");
}

#[test]
fn what_cannot_be_kept_is_refused_with_what_to_send() {
    let folder = Scratch::new("inboxing-wrong");
    let board = opened(&folder);
    let bia = person("bia", Role::Viewer);
    let many: Vec<String> = (0..101).map(|at| format!("\"k{at}\"")).collect();
    let many = format!(r#"{{"keys":[{}]}}"#, many.join(","));
    for (line, body) in [
        ("POST /api/inbox/read", "{}"),
        ("POST /api/inbox/read", r#"{"keys":[]}"#),
        ("POST /api/inbox/read", r#"{"keys":["a b"]}"#),
        ("POST /api/inbox/read", many.as_str()),
        ("POST /api/inbox/snooze", r#"{"key":"c:1","until":1}"#),
        ("POST /api/inbox/snooze", r#"{"key":"../c","until":null}"#),
        ("POST /api/inbox/snooze", r#"{"key":"c:1","until":"later"}"#),
    ] {
        let (status, told) = call(&board, &bia, (line, body));
        assert_eq!(status, 400, "{body}: {}", told.to_json());
        assert!(
            !told
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty()
        );
    }
    assert!(!folder.0.join("home/board/inbox.json").exists());
}
