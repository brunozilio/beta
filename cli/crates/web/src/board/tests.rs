use super::{Answer, Asked, Board, Boarded, Events, Heard};
use crate::browsers::Reaching;
use crate::door::Door;
use crate::site::{Site, serve};
use access::{Identity, Principal, Role};
use httpd::Server;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct Two;

impl Identity for Two {
    fn identify(&self, credential: &str) -> Option<Principal> {
        let role = match credential {
            "ana" => Role::Admin,
            "bia" => Role::Operator,
            _ => return None,
        };
        Some(Principal {
            id: credential.to_string(),
            name: credential.to_string(),
            role,
        })
    }

    fn signed(&self, name: &str, password: &str) -> Option<String> {
        (password == "right").then(|| name.to_string())
    }

    fn mark(&self, credential: &str) -> Option<String> {
        self.identify(credential)
            .map(|_| format!("mark of {credential}"))
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark.strip_prefix("mark of ")?)
    }
}

fn site(board: Option<Boarded>) -> Server {
    site_with(board, None)
}

pub(crate) fn site_with(board: Option<Boarded>, browsers: Option<Reaching>) -> Server {
    crewed(board, browsers, None)
}

pub(crate) fn crewed(
    board: Option<Boarded>,
    browsers: Option<Reaching>,
    crew: Option<Arc<dyn crate::Crew>>,
) -> Server {
    serve(Site {
        people: None,
        browsers,
        address: "127.0.0.1:0".to_string(),
        url: None,
        door: Door::new(Arc::new(Two)),
        private: true,
        sign_on: None,
        provisioned: None,
        noted: Box::new(|_, _| {}),
        board,
        documents: None,
        calls: crate::Calls::default(),
        crew,
    })
    .unwrap()
}

#[derive(Default)]
pub(crate) struct Told {
    heard: Mutex<Vec<String>>,
    silent: AtomicBool,
    over: Arc<AtomicBool>,
    locked: AtomicBool,
}

pub(crate) fn board() -> Arc<Told> {
    Arc::new(Told::default())
}

impl Board for Told {
    fn squads(&self, _: &Principal, _: bool) -> json::Value {
        json::Value::Array(Vec::new())
    }

    fn tools(&self, _: &Principal, _: bool, _: &crate::Allowance) -> Vec<json::Value> {
        Vec::new()
    }

    fn used(
        &self,
        _: &Principal,
        _: bool,
        allowance: &crate::Allowance,
        (name, _): (&str, &json::Value),
    ) -> Result<json::Value, String> {
        Ok(json::Value::String(format!(
            "{name} by {}",
            allowance.client
        )))
    }

    fn answer(&self, asked: &Asked, person: &Principal, alone: bool) -> Answer {
        while self.silent.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(10));
        }
        let body = String::from_utf8_lossy(&asked.body);
        self.heard.lock().unwrap().push(format!(
            "{} {}?{} {} {alone} {body}",
            asked.method, asked.path, asked.query, person.name
        ));
        Answer {
            status: 200,
            kind: "text/x",
            body: b"the board".to_vec(),
            lasting: false,
        }
    }

    fn locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    fn listen(&self, person: &Principal, _: bool, query: &str) -> Events {
        let (name, over) = (person.name.clone(), Arc::clone(&self.over));
        let query = query.to_string();
        Box::new(move |_| match over.load(Ordering::SeqCst) {
            true => Heard::Over,
            false => {
                thread::sleep(Duration::from_millis(10));
                Heard::Said(format!("data: {name} {query}\n\n"))
            }
        })
    }
}

pub(crate) fn asked(server: &Server, head: &str, body: &str) -> String {
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    let length = body.len();
    write!(
        socket,
        "{head}\r\nHost: localhost\r\nContent-Length: {length}\r\n\r\n{body}"
    )
    .unwrap();
    let mut answer = String::new();
    let _ = socket.read_to_string(&mut answer);
    answer
}

fn signed(server: &Server, name: &str, password: &str) -> String {
    let body = format!(r#"{{"name":"{name}","password":"{password}"}}"#);
    let head = "POST /api/enter HTTP/1.1\r\nOrigin: http://localhost";
    asked(server, head, &body)
}

pub(crate) fn entered(server: &Server, name: &str) -> String {
    let answer = signed(server, name, "right");
    let line = answer.split("Set-Cookie: ").nth(1).unwrap();
    line.split(';').next().unwrap().to_string()
}

#[test]
fn a_name_and_a_password_open_the_server_and_a_wrong_one_does_not() {
    let server = site(None);
    assert!(signed(&server, "ana", "right").starts_with("HTTP/1.1 200"));
    let wrong = signed(&server, "ana", "left");
    assert!(wrong.starts_with("HTTP/1.1 401") && !wrong.contains("Set-Cookie"));
    server.stop();
}

#[test]
fn whoever_enters_reaches_the_board_as_themselves() {
    let board = board();
    let server = site(Some(board.clone() as Boarded));
    let get = |path: &str, cookie: &str| {
        let forged = "X-Person-Role: owner\r\nX-Person-Id: eve";
        let head = format!("GET {path} HTTP/1.1\r\nCookie: {cookie}\r\n{forged}");
        asked(&server, &head, "")
    };
    assert!(!get("/", "").contains("the board"));
    assert!(get("/api/state", "").starts_with("HTTP/1.1 401"));
    assert!(get("/api/events", "").starts_with("HTTP/1.1 401"));
    assert!(board.heard.lock().unwrap().is_empty());
    let (admin, operator) = (entered(&server, "ana"), entered(&server, "bia"));
    let shown = get("/api/state?x=1", &admin);
    assert!(shown.ends_with("the board") && shown.contains("X-Frame-Options: DENY"));
    assert!(shown.contains("Content-Type: text/x"));
    assert!(get("/", &operator).contains("the board"));
    assert!(!get("/own/app.js", &admin).contains("the board"));
    assert!(get("/api/me", &operator).contains(r#""board":true"#));
    assert_eq!(
        *board.heard.lock().unwrap(),
        ["GET /api/state?x=1 ana false ", "GET /? bia true "]
    );
    server.stop();
}

#[test]
fn while_the_server_is_about_to_update_people_only_look_and_sign_in() {
    let board = board();
    let server = site(Some(board.clone() as Boarded));
    let admin = entered(&server, "ana");
    board.locked.store(true, Ordering::SeqCst);
    let sent = |line: &str| {
        let own = format!("{line} HTTP/1.1\r\nCookie: {admin}\r\nOrigin: http://localhost");
        asked(&server, &own, "{}")
    };
    for line in [
        "POST /api/cards",
        "PUT /api/me/language",
        "POST /api/passkey/remove",
        "POST /api/leave/others",
        "POST /api/oauth/unlink",
        "PUT /scim/v2/Users/1",
        "DELETE /api/server/updates",
    ] {
        let refused = sent(line).starts_with("HTTP/1.1 423");
        assert_eq!(refused, !line.contains("/server/"), "{line}");
    }
    for line in [
        "GET /api/state",
        "POST /api/server/update/now",
        "DELETE /api/server/update",
        "POST /api/stay",
        "POST /api/oauth/approve",
    ] {
        assert!(!sent(line).starts_with("HTTP/1.1 423"), "{line}");
    }
    assert!(signed(&server, "bia", "right").starts_with("HTTP/1.1 200"));
    board.locked.store(false, Ordering::SeqCst);
    assert!(sent("POST /api/cards").ends_with("the board"));
    server.stop();
}

fn listening(server: &Server, cookie: &str) -> BufReader<TcpStream> {
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let head = "GET /api/events?language=pt HTTP/1.1\r\nHost: localhost";
    write!(socket, "{head}\r\nCookie: {cookie}\r\n\r\n").unwrap();
    let mut reader = BufReader::new(socket);
    let mut line = String::new();
    while !line.starts_with("data: ") {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0);
    }
    assert_eq!(line, "data: ana language=pt\n");
    reader
}

#[test]
fn a_stream_ends_when_the_person_leaves_and_when_the_board_does() {
    let board = board();
    let server = site(Some(board.clone() as Boarded));
    let admin = entered(&server, "ana");
    let mut stream = listening(&server, &admin);
    let head = format!("POST /api/leave HTTP/1.1\r\nOrigin: http://localhost\r\nCookie: {admin}");
    assert!(asked(&server, &head, "").starts_with("HTTP/1.1 200"));
    let mut rest = String::new();
    stream.read_to_string(&mut rest).unwrap();
    let mut stream = listening(&server, &entered(&server, "ana"));
    board.over.store(true, Ordering::SeqCst);
    stream.read_to_string(&mut rest).unwrap();
    server.stop();
}

#[test]
fn a_change_on_the_board_comes_only_from_the_server_s_own_page() {
    let board = board();
    let server = site(Some(board.clone() as Boarded));
    let heard = || board.heard.lock().unwrap().clone();
    let admin = entered(&server, "ana");
    let post = |origin: &str| {
        let head = format!("POST /api/cards HTTP/1.1\r\nCookie: {admin}\r\nOrigin: {origin}");
        asked(&server, &head, r#"{"title":"a"}"#)
    };
    assert!(post("http://evil.example").starts_with("HTTP/1.1 403"));
    assert!(heard().is_empty());
    assert!(post("http://localhost").contains("the board"));
    assert!(heard()[0].ends_with(r#"{"title":"a"}"#));
    server.stop();
}

#[test]
fn boards_that_take_long_to_answer_do_not_hold_up_everyone_else() {
    let board = board();
    board.silent.store(true, Ordering::SeqCst);
    let server = site(Some(board.clone() as Boarded));
    let admin = entered(&server, "ana");
    let streams: Vec<_> = (0..12).map(|_| listening(&server, &admin)).collect();
    let waiting: Vec<TcpStream> = (0..12)
        .map(|_| {
            let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
            let head = format!("GET /api/state HTTP/1.1\r\nHost: localhost\r\nCookie: {admin}");
            write!(socket, "{head}\r\n\r\n").unwrap();
            socket
        })
        .collect();
    let shown = asked(&server, "GET /own/app.js HTTP/1.1", "");
    assert!(shown.starts_with("HTTP/1.1 200"));
    board.silent.store(false, Ordering::SeqCst);
    drop((streams, waiting));
    server.stop();
}

#[test]
fn a_page_on_another_port_of_the_same_host_reads_nothing_with_the_cookie() {
    let board = board();
    let server = site(Some(board.clone() as Boarded));
    let admin = entered(&server, "ana");
    let get = |path: &str, sent: &str| {
        let head = format!("GET {path} HTTP/1.1\r\nCookie: {admin}{sent}");
        asked(&server, &head, "")
    };
    let other = "\r\nOrigin: http://localhost:9999\r\nSec-Fetch-Site: same-site";
    let fetched = "\r\nSec-Fetch-Site: same-site\r\nSec-Fetch-Mode: no-cors";
    let opened = "\r\nSec-Fetch-Site: same-site\r\nSec-Fetch-Mode: navigate";
    assert!(get("/api/state", other).starts_with("HTTP/1.1 401"));
    assert!(get("/api/events", other).starts_with("HTTP/1.1 401"));
    assert!(get("/api/state", fetched).starts_with("HTTP/1.1 401"));
    assert!(get("/api/me", other).contains(r#""name":null"#));
    let page = get("/", opened);
    assert!(page.starts_with("HTTP/1.1 200") && !page.contains("the board"));
    let posted = format!("POST /api/cards HTTP/1.1\r\nCookie: {admin}{other}");
    assert!(asked(&server, &posted, "{}").starts_with("HTTP/1.1 403"));
    let forged = format!(
        "POST /api/cards HTTP/1.1\r\nCookie: {admin}\r\nOrigin: http://localhost\r\nSec-Fetch-Site: same-site"
    );
    assert!(asked(&server, &forged, "{}").starts_with("HTTP/1.1 403"));
    assert!(board.heard.lock().unwrap().is_empty());
    let own = "\r\nSec-Fetch-Site: same-origin";
    assert!(get("/api/state", own).ends_with("the board"));
    assert!(get("/", "\r\nSec-Fetch-Site: none").ends_with("the board"));
    assert!(get("/api/state", "").ends_with("the board"));
    assert!(get("/api/me", own).contains(r#""name":"ana""#));
    server.stop();
}

#[test]
fn what_lasts_is_kept_by_the_browser_and_everything_else_is_not() {
    let font = super::head(200, ("font/woff2", true), Some(4));
    assert!(font.contains("Cache-Control: private, max-age=31536000, immutable\r\n"));
    assert!(!font.contains("no-store"));
    let page = super::head(200, ("text/css;charset=utf-8", false), Some(4));
    assert!(page.contains("Cache-Control: no-store\r\n"));
}
