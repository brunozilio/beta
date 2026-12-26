use crate::owners::Owner;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{list, text};
use crate::{Asked, Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use testkit::Fixed;

const AGENT: &str = r#"#!/bin/sh
if [ "$1" = accounts ]; then
  echo '{"accounts":[],"tools":[],"catalog":[{"name":"notion","label":"Notion","servers":["https://mcp.notion.test/mcp"]}]}'
  exit 0
fi
while read -r line; do :; done
"#;

fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/agent", AGENT);
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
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
        people: Arc::new(Folk::with(&[("ana", Role::Admin), ("bia", Role::Operator)])),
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

#[test]
fn a_person_asks_for_a_tool_and_only_an_administrator_answers() {
    let folder = Scratch::new("approving");
    let board = opened(&folder);
    let (ana, bia) = (person("ana", Role::Admin), person("bia", Role::Operator));
    let ask = ("POST /api/tools", r#"{"tool":"notion"}"#);
    assert_eq!(call(&board, &person("cid", Role::Viewer), ask).0, 403);
    assert_eq!(call(&board, &ana, ask).0, 400);
    let (status, told) = call(&board, &bia, ask);
    assert_eq!(status, 200, "{}", told.to_json());
    assert_eq!(text(&list(&told, "asks")[0], "state"), "waiting");
    let (_, state) = call(&board, &ana, ("GET /api/state", ""));
    let waiting = list(state.get("allowed").unwrap(), "asks").to_vec();
    assert_eq!(text(&waiting[0], "label"), "Notion");
    let id = text(&waiting[0], "id");
    let body = format!(r#"{{"id":"{id}","act":"approve","changes":true}}"#);
    let answer = ("PUT /api/tools", body.as_str());
    assert_eq!(call(&board, &bia, answer).0, 403);
    let (status, told) = call(&board, &ana, answer);
    assert_eq!((status, list(&told, "asks").len()), (200, 0));
    assert_eq!(call(&board, &ana, answer).0, 409);
    let mine = call(&board, &bia, ("GET /api/tools", "")).1;
    assert_eq!(text(&list(&mine, "asks")[0], "state"), "approved");
    let lent = board.flow.lent(&Owner::from(&bia)).unwrap().unwrap();
    let grants = parsed(&lent);
    let grant = &list(&grants, "grants")[0];
    assert_eq!(text(grant, "name"), "notion");
    assert_eq!(grant.get("changes"), Some(&Value::Bool(true)));
    let acts = fs::read_to_string(folder.0.join("acts")).unwrap();
    assert!(acts.contains("bia tool ask") && acts.contains("ana tool approve"));
    board.stop();
}

#[test]
fn a_request_that_says_too_little_is_refused_and_so_is_one_while_own_tools_are_off() {
    let folder = Scratch::new("approving-off");
    let board = opened(&folder);
    let (ana, bia) = (person("ana", Role::Admin), person("bia", Role::Operator));
    for (line, body, who) in [
        ("POST /api/tools", r#"{"tool":"docs"}"#, &bia),
        ("PUT /api/tools", r#"{"id":"x"}"#, &ana),
    ] {
        assert_eq!(call(&board, who, (line, body)).0, 400, "{line}");
    }
    let off = ("PUT /api/permissions", r#"{"tools":false}"#);
    assert_eq!(call(&board, &ana, off).0, 200);
    let ask = ("POST /api/tools", r#"{"tool":"notion"}"#);
    assert_eq!(call(&board, &bia, ask).0, 403);
    board.stop();
}
