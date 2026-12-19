use super::Board;
use crate::door::Door;
use crate::site::{Site, serve};
use access::{Identity, Principal, Role};
use httpd::Server;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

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
}

fn site(board: Option<Board>) -> Server {
    serve(Site {
        address: "127.0.0.1:0".to_string(),
        url: None,
        door: Door::new(Arc::new(Two)),
        private: true,
        sign_on: None,
        provisioned: None,
        noted: Box::new(|_, _| {}),
        board,
    })
    .unwrap()
}

type Heard = Arc<Mutex<Vec<String>>>;

fn board() -> (Board, Heard) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let heard = Heard::default();
    let kept = Arc::clone(&heard);
    thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut said = String::new();
            while !said.ends_with("\r\n\r\n") && reader.read_line(&mut said).unwrap() > 0 {}
            let length = said.split("Content-Length: ").nth(1).unwrap();
            let length: usize = length.lines().next().unwrap().parse().unwrap();
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body).unwrap();
            said.push_str(&String::from_utf8(body).unwrap());
            kept.lock().unwrap().push(said);
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nCache-Control: public\r\nContent-Type: text/x\r\n\r\nthe board")
                .unwrap();
        }
    });
    (Arc::new(move |_| Some(port)), heard)
}

fn asked(server: &Server, head: &str, body: &str) -> String {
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

fn entered(server: &Server, name: &str) -> String {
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
fn whoever_enters_reaches_the_board_as_themselves_and_their_cookie_stays_behind() {
    let (board, heard) = board();
    let server = site(Some(board));
    let get = |path: &str, cookie: &str| {
        let forged = "X-Person-Role: owner\r\nX-Person-Id: eve";
        let head = format!("GET {path} HTTP/1.1\r\nCookie: {cookie}\r\n{forged}");
        asked(&server, &head, "")
    };
    assert!(!get("/", "").contains("the board"));
    assert!(get("/api/state", "").starts_with("HTTP/1.1 401"));
    assert!(heard.lock().unwrap().is_empty());
    let (admin, operator) = (entered(&server, "ana"), entered(&server, "bia"));
    let shown = get("/api/state?x=1", &admin);
    assert!(shown.ends_with("the board") && shown.contains("X-Frame-Options: DENY"));
    assert!(!shown.contains("Cache-Control: public"));
    assert!(get("/", &operator).contains("the board"));
    assert!(!get("/own/app.js", &admin).contains("the board"));
    assert!(get("/api/me", &operator).contains(r#""board":true"#));
    let heard = heard.lock().unwrap();
    assert!(heard[0].starts_with("GET /api/state?x=1 HTTP/1.1\r\nHost: 127.0.0.1:"));
    let person = |role: &str, id: &str, sees: &str| {
        format!(
            "X-Person-Id: {id}\r\nX-Person-Name: {id}\r\nX-Person-Role: {role}\r\nX-Person-Sees: {sees}\r\n"
        )
    };
    assert!(heard[0].contains(&person("admin", "ana", "all")));
    assert!(heard[1].contains(&person("operator", "bia", "own")));
    let said = heard.join("").to_lowercase();
    assert!(!said.contains("cookie") && !said.contains("eve"));
    server.stop();
}

#[test]
fn a_name_cannot_add_lines_to_what_the_board_is_told() {
    assert_eq!(super::escaped("ana@a.co"), "ana@a.co");
    assert_eq!(super::escaped("a\r\nX: é"), "a%0D%0AX%3A%20%C3%A9");
}

#[test]
fn a_change_on_the_board_comes_only_from_the_server_s_own_page() {
    let (board, heard) = board();
    let server = site(Some(board));
    let admin = entered(&server, "ana");
    let post = |origin: &str| {
        let head = format!("POST /api/cards HTTP/1.1\r\nCookie: {admin}\r\nOrigin: {origin}");
        asked(&server, &head, r#"{"title":"a"}"#)
    };
    assert!(post("http://evil.example").starts_with("HTTP/1.1 403"));
    assert!(heard.lock().unwrap().is_empty());
    assert!(post("http://localhost").contains("the board"));
    assert!(heard.lock().unwrap()[0].ends_with(r#"{"title":"a"}"#));
    server.stop();
}

#[test]
fn a_board_that_does_not_answer_is_opened_again() {
    let (alive, _) = board();
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let gone = closed.local_addr().unwrap().port();
    drop(closed);
    let server = site(Some(Arc::new(move |again| {
        if again { alive(false) } else { Some(gone) }
    })));
    let admin = entered(&server, "ana");
    let shown = asked(&server, &format!("GET / HTTP/1.1\r\nCookie: {admin}"), "");
    assert!(shown.contains("the board"));
    server.stop();
}

#[test]
fn boards_that_take_long_to_answer_do_not_hold_up_everyone_else() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    let server = site(Some(Arc::new(move |_| Some(port))));
    let admin = entered(&server, "ana");
    let waiting: Vec<TcpStream> = (0..12)
        .map(|_| {
            let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
            let head = format!("GET /api/events HTTP/1.1\r\nHost: localhost\r\nCookie: {admin}");
            write!(socket, "{head}\r\n\r\n").unwrap();
            socket
        })
        .collect();
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    socket
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    write!(
        socket,
        "GET /own/app.js HTTP/1.1\r\nHost: localhost\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    socket.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"));
    drop(waiting);
    drop(silent);
    server.stop();
}
