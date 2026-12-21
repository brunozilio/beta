use super::{chosen, current};
use crate::people::Person;
use crate::projects::Project;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{object, string, text};
use crate::{Asked, Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use testkit::Fixed;

const SHOP: &str = "11111111-1111-1111-1111-111111111111";
const PAY: &str = "22222222-2222-2222-2222-222222222222";
const OWN: &str = "33333333-3333-3333-3333-333333333333";

fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/agent", "#!/bin/sh\nwhile read -r line; do :; done\n");
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(folder.0.join("bin/agent"), mode).unwrap();
    let log = folder.0.join("acts");
    let noted: crate::Noted = Arc::new(move |person, did, fields| {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&log)
            .unwrap();
        let fields: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
        writeln!(file, "{} {did} {}", person.id, fields.join(" ")).unwrap();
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
        alone: false,
    }
}

fn squad(board: &Board, id: &str, name: &str, owner: Option<&str>) {
    let mut fields = vec![("id", string(id)), ("name", string(name))];
    if let Some(owner) = owner {
        fields.push(("owner", object(vec![("id", string(owner))])));
    }
    board.flow.projects.put(Project(object(fields))).unwrap();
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

fn names(state: &Value) -> Vec<String> {
    let all = state.get("squads").and_then(Value::as_array).unwrap();
    all.iter()
        .map(|each| text(each, "name").to_string())
        .collect()
}

#[test]
fn the_squad_is_an_id_of_thirty_six_letters_digits_and_hyphens() {
    assert_eq!(chosen(&parsed(&format!(r#"{{"id":"{SHOP}"}}"#))), Ok(SHOP));
    for wrong in [r#"{}"#, r#"{"id":7}"#, r#"{"id":"../x"}"#, r#"{"id":""}"#] {
        assert!(chosen(&parsed(wrong)).is_err(), "{wrong}");
    }
}

#[test]
fn the_current_squad_is_the_one_kept_while_it_exists_and_else_the_first() {
    let squads = vec![
        ("a".to_string(), "A".to_string()),
        ("b".to_string(), "B".to_string()),
    ];
    assert_eq!(current(&squads, "b"), "b");
    assert_eq!(current(&squads, "gone"), "a");
    assert_eq!(current(&[], "b"), "");
}

#[test]
fn each_person_switches_their_own_squad_and_the_state_tells_it_back() {
    let folder = Scratch::new("squad-own");
    let board = opened(&folder);
    squad(&board, SHOP, "Shop", None);
    squad(&board, PAY, "Payments", None);
    let (ana, bia) = (person("ana", Role::Admin), person("bia", Role::Viewer));
    let (_, before) = call(&board, &bia, ("GET /api/state", ""));
    assert_eq!(names(&before), ["Payments", "Shop"]);
    assert_eq!(text(&before, "squad"), PAY);
    assert_eq!(text(&before, "role"), "viewer");
    let body = format!(r#"{{"id":"{SHOP}"}}"#);
    let (status, told) = call(&board, &bia, ("PUT /api/squad", &body));
    assert_eq!(
        (status, text(&told, "squad")),
        (200, SHOP),
        "{}",
        told.to_json()
    );
    let (_, after) = call(&board, &bia, ("GET /api/state", ""));
    assert_eq!(text(&after, "squad"), SHOP);
    let (_, other) = call(&board, &ana, ("GET /api/state", ""));
    assert_eq!(text(&other, "squad"), PAY);
    let acts = fs::read_to_string(folder.0.join("acts")).unwrap();
    assert!(
        acts.contains(&format!("bia squad switch squad={SHOP}")),
        "{acts}"
    );
    board.stop();
}

#[test]
fn a_squad_that_is_gone_or_not_theirs_is_refused_and_a_removed_one_falls_back() {
    let folder = Scratch::new("squad-refused");
    let board = opened(&folder);
    squad(&board, SHOP, "Shop", None);
    squad(&board, OWN, "Ana's own", Some("ana"));
    let bia = person("bia", Role::Operator);
    let (_, state) = call(&board, &bia, ("GET /api/state", ""));
    assert_eq!(names(&state), ["Shop"]);
    for id in [OWN, PAY] {
        let body = format!(r#"{{"id":"{id}"}}"#);
        let (status, told) = call(&board, &bia, ("PUT /api/squad", &body));
        assert_eq!(status, 400, "{}", told.to_json());
        assert!(text(&told, "error").contains("choose another"));
    }
    let (status, _) = call(&board, &bia, ("PUT /api/squad", r#"{"id":"x"}"#));
    assert_eq!(status, 400);
    let body = format!(r#"{{"id":"{SHOP}"}}"#);
    assert_eq!(call(&board, &bia, ("PUT /api/squad", &body)).0, 200);
    board.flow.projects.remove(SHOP).unwrap();
    let (_, state) = call(&board, &bia, ("GET /api/state", ""));
    assert_eq!((text(&state, "squad"), names(&state).len()), ("", 0));
    board.stop();
}

#[test]
fn a_file_of_squads_that_cannot_be_read_is_never_written_over() {
    let folder = Scratch::new("squad-broken");
    let board = opened(&folder);
    squad(&board, SHOP, "Shop", None);
    let file = board.flow.data.join("squads.json");
    fs::write(&file, "[").unwrap();
    let bia = person("bia", Role::Viewer);
    let body = format!(r#"{{"id":"{SHOP}"}}"#);
    let (status, told) = call(&board, &bia, ("PUT /api/squad", &body));
    assert_eq!(status, 500, "{}", told.to_json());
    assert!(text(&told, "error").contains("fix or remove it"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "[");
    board.stop();
}

#[test]
fn the_files_of_the_current_squad_are_named_by_their_repository_and_kept_from_viewers() {
    let folder = Scratch::new("squad-files");
    let board = opened(&folder);
    let repo = folder.0.join("work/shop");
    crate::testing::repository(&repo);
    let folders = Value::Array(vec![string(repo.to_string_lossy())]);
    let fields = vec![
        ("id", string(SHOP)),
        ("name", string("Shop")),
        ("folders", folders),
    ];
    board.flow.projects.put(Project(object(fields))).unwrap();
    let bia = person("bia", Role::Operator);
    let (status, told) = call(&board, &bia, ("GET /api/squad/files", ""));
    assert_eq!(status, 200, "{}", told.to_json());
    let files = told.get("files").and_then(Value::as_array).unwrap();
    assert_eq!(files, &vec![string("shop/a.ts")]);
    let eva = person("eva", Role::Viewer);
    assert_eq!(call(&board, &eva, ("GET /api/squad/files", "")).0, 403);
    board.stop();
}
