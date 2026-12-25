use crate::board::Asked;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{list, text};
use crate::{Board, Opening};
use access::Role;
use encoding::base64::encode;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        "00000000-0000-4000-8000-000000000000".to_string()
    }
}

fn opened(folder: &Scratch, folk: Arc<Folk>) -> Arc<Board> {
    let acts = folder.0.join("acts");
    let noted: crate::Noted = Arc::new(move |person, did, _| {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&acts)
            .unwrap();
        writeln!(file, "{} {did}", person.id).unwrap();
    });
    folder.write("agent", "#!/bin/sh\nwhile read -r line; do :; done\n");
    fs::set_permissions(folder.0.join("agent"), fs::Permissions::from_mode(0o755)).unwrap();
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("agent"),
        workspace: folder.0.clone(),
        environment: environment(),
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted,
        people: folk,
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

fn call(board: &Board, who: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let (method, address) = line.split_once(' ').unwrap();
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let asked = Asked {
        method,
        path,
        query,
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, who);
    let told = parsed(&String::from_utf8(reply.body).unwrap());
    (reply.status, told)
}

fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(64u32.to_be_bytes());
    bytes.extend(64u32.to_be_bytes());
    bytes
}

#[test]
fn each_person_sets_their_own_name_and_photo_and_everyone_sees_them() {
    let folder = Scratch::new("profile");
    let folk = Arc::new(Folk::with(&[("ana", Role::Admin), ("bia", Role::Viewer)]));
    let board = opened(&folder, folk.clone());
    let bia = person("bia", Role::Viewer);
    let renamed = call(
        &board,
        &bia,
        ("PUT /api/profile", r#"{"name":" Bia Souza "}"#),
    );
    assert_eq!(renamed.0, 200, "{}", renamed.1.to_json());
    assert_eq!(text(&renamed.1, "name"), "Bia Souza");
    assert_eq!(text(&renamed.1, "given"), "bia");
    let body = format!(r#"{{"photo":"{}"}}"#, encode(&png()));
    let (status, told) = call(&board, &bia, ("PUT /api/profile/photo", &body));
    assert_eq!(status, 200, "{}", told.to_json());
    assert!(text(&told, "photo").ends_with(".png"));
    let ana = person("ana", Role::Admin);
    let (_, state) = call(&board, &ana, ("GET /api/state", ""));
    let shown = list(&state, "people");
    let found = shown.iter().find(|each| text(each, "id") == "bia").unwrap();
    assert_eq!(text(found, "name"), "Bia Souza");
    assert!(!text(found, "photo").is_empty());
    let (status, photo) = call(&board, &ana, ("GET /api/profile/photo?id=bia", ""));
    assert_eq!(status, 200);
    let data = format!("data:image/png;base64,{}", encode(&png()));
    assert_eq!(text(&photo, "data"), data);
    let (status, _) = call(&board, &bia, ("DELETE /api/profile/photo", ""));
    assert_eq!(status, 200);
    let (_, photo) = call(&board, &ana, ("GET /api/profile/photo?id=bia", ""));
    assert_eq!(text(&photo, "data"), "");
    let acts = fs::read_to_string(folder.0.join("acts")).unwrap();
    for did in [
        "bia profile name",
        "bia profile photo",
        "bia profile photo remove",
    ] {
        assert!(acts.contains(did), "{acts}");
    }
    assert!(!acts.contains("Souza"));
    board.stop();
}

#[test]
fn a_wrong_name_or_photo_is_refused_and_a_private_person_sees_only_their_own() {
    let folder = Scratch::new("profile-refused");
    let folk = Arc::new(Folk::with(&[("ana", Role::Admin)]));
    let board = opened(&folder, folk.clone());
    let ana = person("ana", Role::Admin);
    let long = format!(r#"{{"name":"{}"}}"#, "a".repeat(65));
    assert_eq!(call(&board, &ana, ("PUT /api/profile", &long)).0, 400);
    let gif = format!(r#"{{"photo":"{}"}}"#, encode(b"GIF89a\x01\0\x01\0"));
    let (status, told) = call(&board, &ana, ("PUT /api/profile/photo", &gif));
    assert_eq!((status, text(&told, "error").contains("PNG")), (400, true));
    let wrong = r#"{"photo":"%%%"}"#;
    assert_eq!(call(&board, &ana, ("PUT /api/profile/photo", wrong)).0, 400);
    assert!(folk.1.lock().unwrap().is_empty());
    let alone = Person {
        alone: true,
        ..person("olga", Role::Operator)
    };
    let asked = ("GET /api/profile/photo?id=ana", "");
    assert_eq!(call(&board, &alone, asked).0, 404);
    let viewer = person("vic", Role::Viewer);
    assert_eq!(
        call(&board, &viewer, ("PUT /api/profile", r#"{"name":"V"}"#)).0,
        200
    );
    board.stop();
}

#[test]
fn each_person_keeps_an_email_only_they_see_and_a_wrong_one_is_refused() {
    let folder = Scratch::new("profile-email");
    let folk = Arc::new(Folk::with(&[("ana", Role::Admin), ("bia", Role::Viewer)]));
    let board = opened(&folder, folk.clone());
    let bia = person("bia", Role::Viewer);
    let asked = ("PUT /api/profile/email", r#"{"email":" bia@example.com "}"#);
    let (status, told) = call(&board, &bia, asked);
    assert_eq!(status, 200, "{}", told.to_json());
    assert_eq!(text(&told, "email"), "bia@example.com");
    let (_, mine) = call(&board, &bia, ("GET /api/profile", ""));
    assert_eq!(text(&mine, "email"), "bia@example.com");
    let ana = person("ana", Role::Admin);
    let (_, theirs) = call(&board, &ana, ("GET /api/profile", ""));
    assert_eq!(text(&theirs, "email"), "");
    let (_, state) = call(&board, &ana, ("GET /api/state", ""));
    assert!(!state.to_json().contains("bia@example.com"));
    let (_, people) = call(&board, &ana, ("GET /api/people", ""));
    assert!(!people.to_json().contains("bia@example.com"));
    let wrong = ("PUT /api/profile/email", r#"{"email":"bia at example"}"#);
    let (status, told) = call(&board, &bia, wrong);
    assert_eq!(
        (status, text(&told, "error").contains("ana@example.com")),
        (400, true)
    );
    let (_, mine) = call(&board, &bia, ("PUT /api/profile/email", r#"{"email":""}"#));
    assert_eq!(text(&mine, "email"), "");
    let acts = fs::read_to_string(folder.0.join("acts")).unwrap();
    assert!(acts.contains("bia profile email"), "{acts}");
    assert!(!acts.contains("example.com"));
    board.stop();
}

#[test]
fn the_page_speaks_the_language_its_person_saved_whatever_the_browser_asks() {
    let (folder, folk) = (
        Scratch::new("spoken"),
        Arc::new(Folk::with(&[("ana", Role::Admin)])),
    );
    let board = opened(&folder, folk.clone());
    let words = |id: &str| {
        let who = person(id, Role::Viewer);
        let (status, told) = call(&board, &who, ("GET /api/words?language=en", ""));
        assert_eq!(status, 200);
        (
            text(&told, "language").to_string(),
            told.get("saved") == Some(&Value::Bool(true)),
        )
    };
    assert_eq!(words("ana"), ("en".to_string(), false));
    for id in ["ana", "sso:1", "owner"] {
        access::People::speak(&*folk, id, "pt").unwrap();
        assert_eq!(words(id), ("pt".to_string(), true), "{id}");
    }
    access::People::speak(&*folk, "ana", "tlh").unwrap();
    assert_eq!(words("ana"), ("en".to_string(), false));
    board.stop();
}

#[test]
fn only_who_has_a_password_here_is_told_so() {
    let folder = Scratch::new("profile-password");
    let folk = Arc::new(Folk::with(&[("bia", Role::Viewer)]));
    let board = opened(&folder, folk);
    let own = |id: &str, role: Role| {
        let (_, told) = call(&board, &person(id, role), ("GET /api/profile", ""));
        told.get("password") == Some(&Value::Bool(true))
    };
    assert!(own("bia", Role::Viewer));
    assert!(!own("sso:1", Role::Viewer) && !own("owner", Role::Owner));
}
