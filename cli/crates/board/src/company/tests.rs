use super::Company;
use crate::board::Asked;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Kept(Mutex<Vec<String>>);

impl Company for Kept {
    fn read(&self) -> Result<Value, String> {
        Ok(parsed(r#"{"kind":"oidc","secret":"kept"}"#))
    }

    fn change(&self, given: &Value) -> Result<Value, String> {
        self.0.lock().unwrap().push(given.to_json());
        match given.get("kind").and_then(Value::as_str) {
            Some("oidc") => self.read(),
            _ => Err("server.sso.issuer is missing".to_string()),
        }
    }

    fn token(&self) -> Result<Value, String> {
        Ok(parsed(r#"{"token":"t"}"#))
    }

    fn test(&self, _: &Value) -> Result<Value, String> {
        Ok(parsed(r#"{"reached":"id.acme.com"}"#))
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
        let fields: Vec<String> = fields.iter().map(|(n, v)| format!(" {n}={v}")).collect();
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
        random: Arc::new(testkit::Fixed),
        noted,
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

fn person(role: Role) -> Person {
    Person {
        id: role.name().to_string(),
        name: role.name().to_string(),
        role,
        alone: false,
    }
}

fn call(board: &Board, role: Role, line: &str, body: &str) -> (u16, Value) {
    let (method, path) = line.split_once(' ').unwrap();
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, &person(role));
    let told = parsed(&String::from_utf8(reply.body).unwrap());
    (reply.status, told)
}

#[test]
fn the_company_sign_in_is_offered_only_where_the_program_lends_it() {
    let folder = Scratch::new("company-none");
    let board = opened(&folder);
    assert_eq!(call(&board, Role::Owner, "GET /api/company", "").0, 404);
    board.stop();
}

#[test]
fn only_an_administrator_reads_or_changes_the_company_sign_in() {
    let folder = Scratch::new("company-roles");
    let board = opened(&folder);
    let kept = Arc::new(Kept::default());
    board.sign_ons(kept.clone());
    for role in [Role::Operator, Role::Approver, Role::Viewer] {
        assert_eq!(call(&board, role, "GET /api/company", "").0, 403);
        assert_eq!(call(&board, role, "PUT /api/company", "{}").0, 403);
        assert_eq!(call(&board, role, "POST /api/company/token", "").0, 403);
        assert_eq!(call(&board, role, "POST /api/company/test", "{}").0, 403);
    }
    assert!(kept.0.lock().unwrap().is_empty());
    let (status, told) = call(&board, Role::Admin, "GET /api/company", "");
    assert_eq!(
        (status, told.get("kind")),
        (200, Some(&Value::String("oidc".into())))
    );
    let tested = call(&board, Role::Admin, "POST /api/company/test", "{}");
    assert_eq!(tested.0, 200);
    let refused = call(
        &board,
        Role::Admin,
        "PUT /api/company",
        r#"{"kind":"saml"}"#,
    );
    assert_eq!(refused.0, 400);
    assert!(refused.1.to_json().contains("issuer is missing"));
    board.stop();
}

#[test]
fn a_change_is_audited_without_its_secret() {
    let folder = Scratch::new("company-audit");
    let board = opened(&folder);
    board.sign_ons(Arc::new(Kept::default()));
    let body = r#"{"kind":"oidc","secret":"s3cret-value","directory":true}"#;
    assert_eq!(call(&board, Role::Admin, "PUT /api/company", body).0, 200);
    assert_eq!(
        call(&board, Role::Admin, "POST /api/company/token", "").0,
        200
    );
    let gone = r#"{"kind":"none","secret":null}"#;
    assert_eq!(call(&board, Role::Owner, "PUT /api/company", gone).0, 400);
    let acts = folder.read("acts");
    assert!(acts.contains("admin sign-in change kind=oidc directory=on secret=replaced"));
    assert!(acts.contains("admin directory token"));
    assert!(acts.contains("owner sign-in change failed kind=none secret=removed"));
    assert!(!acts.contains("s3cret"));
    board.stop();
}
