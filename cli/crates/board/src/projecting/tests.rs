use super::{changed, members};
use crate::board::Asked;
use crate::people::Person;
use crate::roster::Known;
use crate::testing::{Folk, Scratch, environment, parsed, repository};
use crate::value::{list, text};
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

struct Ids(AtomicU64);

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        let count = self.0.fetch_add(1, Ordering::SeqCst);
        format!("{count:08x}-0000-4000-8000-000000000000")
    }
}

fn known(id: &str) -> Known {
    Known {
        id: id.to_string(),
        name: id.to_uppercase(),
    }
}

fn person(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: false,
    }
}

fn opened(folder: &Scratch) -> Arc<Board> {
    let acts = folder.0.join("acts");
    let noted: crate::Noted = Arc::new(move |person, did, fields| {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&acts)
            .unwrap();
        let fields: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!(" {name}={value}"))
            .collect();
        writeln!(file, "{} {did}{}", person.id, fields.concat()).unwrap();
    });
    folder.write("agent", "#!/bin/sh\nwhile read -r line; do :; done\n");
    fs::set_permissions(folder.0.join("agent"), fs::Permissions::from_mode(0o755)).unwrap();
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("agent"),
        workspace: folder.0.clone(),
        environment: environment(),
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids(AtomicU64::new(1))),
        noted,
        people: Arc::new(Folk::default()),
    })
    .unwrap()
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
    (
        reply.status,
        parsed(&String::from_utf8(reply.body).unwrap()),
    )
}

#[test]
fn members_are_known_people_kept_once_and_left_alone_when_not_given() {
    let people = [known("ana"), known("bia")];
    let kept = [Value::String("gone".to_string())];
    let asked = |body: &str| members(parsed(body).get("members"), &kept, &people);
    assert_eq!(asked("{}").unwrap(), kept);
    assert_eq!(asked(r#"{"members":null}"#).unwrap(), kept);
    let found = asked(r#"{"members":["ana","gone","ana"]}"#).unwrap();
    assert_eq!(Value::Array(found).to_json(), r#"["ana","gone"]"#);
    assert!(
        asked(r#"{"members":["eve"]}"#)
            .unwrap_err()
            .contains("eve is not someone")
    );
    assert!(asked(r#"{"members":"ana"}"#).unwrap_err().contains("list"));
    assert!(asked(r#"{"members":[1]}"#).unwrap_err().contains("list"));
    let many: Vec<String> = (0..201).map(|_| "\"ana\"".to_string()).collect();
    let many = format!(r#"{{"members":[{}]}}"#, many.join(","));
    assert!(asked(&many).unwrap_err().contains("at most 200"));
}

#[test]
fn a_change_of_members_names_who_came_and_who_left() {
    let ids = |all: &[&str]| -> Vec<Value> {
        all.iter().map(|id| Value::String(id.to_string())).collect()
    };
    assert_eq!(
        changed(&ids(&["a", "b"]), &ids(&["b", "c"])),
        ("c".to_string(), "a".to_string())
    );
    assert_eq!(
        changed(&ids(&["a"]), &ids(&["a"])),
        (String::new(), String::new())
    );
}

#[test]
fn only_an_administrator_changes_who_is_in_a_squad_and_it_is_audited() {
    let folder = Scratch::new("squad-members");
    let board = opened(&folder);
    repository(&folder.0.join("repos/api"));
    let admin = person("ana", Role::Admin);
    let bia = person("bia", Role::Operator);
    assert_eq!(call(&board, &bia, ("GET /api/state", "")).0, 200);
    let body = format!(r#"{{"name":"Shop","folders":["{}/repos"]}}"#, folder.text());
    let (status, made) = call(&board, &admin, ("POST /api/projects", &body));
    assert_eq!(status, 200, "{}", made.to_json());
    assert_eq!(list(&made, "members").len(), 0);
    let address = format!("PUT /api/projects/{}", text(&made, "id"));
    let (status, refused) = call(&board, &admin, (&address, r#"{"members":["eve"]}"#));
    assert_eq!(
        (status, text(&refused, "error").contains("eve")),
        (400, true)
    );
    let (status, saved) = call(&board, &admin, (&address, r#"{"members":["bia","ana"]}"#));
    assert_eq!(status, 200, "{}", saved.to_json());
    assert_eq!(list(&saved, "members").len(), 2);
    let allow = ("PUT /api/permissions", r#"{"projects":true}"#);
    assert_eq!(call(&board, &admin, allow).0, 200);
    assert_eq!(
        call(&board, &bia, (&address, r#"{"members":["bia"]}"#)).0,
        403
    );
    let shelf = crate::hub::shelf(&folder.0.join("home"), &crate::owners::Owner::from(&bia));
    repository(&shelf.join("acme/shop"));
    let hers = format!(
        r#"{{"name":"Hers","folders":["{}"]}}"#,
        shelf.join("acme/shop").display()
    );
    let (status, own) = call(&board, &bia, ("POST /api/projects", &hers));
    assert_eq!(status, 200, "{}", own.to_json());
    let address = format!("PUT /api/projects/{}", text(&own, "id"));
    let (status, refused) = call(&board, &bia, (&address, r#"{"members":["ana"]}"#));
    assert_eq!(
        (status, text(&refused, "error")),
        (403, "only an administrator changes who is in a squad")
    );
    assert_eq!(
        call(&board, &bia, (&address, r#"{"members":[],"name":"Mine"}"#)).0,
        200
    );
    let acts = fs::read_to_string(folder.0.join("acts")).unwrap();
    let line = format!(
        "ana project members project={} added=bia,ana",
        text(&made, "id")
    );
    assert!(acts.contains(&line), "{acts}");
    let (_, state) = call(&board, &admin, ("GET /api/state", ""));
    let shop = list(&state, "projects")
        .iter()
        .find(|each| text(each, "name") == "Shop");
    assert_eq!(list(shop.unwrap(), "members").len(), 2);
    board.stop();
}
