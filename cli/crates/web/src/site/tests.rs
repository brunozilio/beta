use super::{POLICY, Site, serve};
use crate::directory::Provisioned;
use crate::door::Door;
use access::{Admitted, Begun, Identity, Principal, Role, SignOn};
use httpd::Server;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

struct One;

impl Identity for One {
    fn identify(&self, credential: &str) -> Option<Principal> {
        (credential == "ana-key").then(|| Principal {
            id: "ana".to_string(),
            name: "ana".to_string(),
            role: Role::Viewer,
        })
    }
}

struct Nobody;

impl scim::Directory for Nobody {
    fn all(&self) -> Vec<scim::User> {
        Vec::new()
    }

    fn put(&self, _: scim::User) -> Result<(), String> {
        Ok(())
    }

    fn remove(&self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn fresh_id(&self) -> Result<String, String> {
        Ok("u1".to_string())
    }
}

struct Company;

impl SignOn for Company {
    fn begin(&self) -> Result<Begun, String> {
        Ok(Begun {
            url: "https://id.acme.com/auth?state=st".to_string(),
            state: "st".to_string(),
        })
    }

    fn finish(&self, state: &str, code: &str) -> Result<Admitted, String> {
        assert_eq!(state, "st");
        if code != "a b" {
            return Err("<b>no group</b>".to_string());
        }
        Ok(Admitted {
            principal: Principal {
                id: "sso:1".to_string(),
                name: "bia@acme.com".to_string(),
                role: Role::Operator,
            },
            lasts: Duration::from_secs(60),
        })
    }
}

fn site(url: Option<&str>, daemon: u16) -> (Server, Door) {
    let door = Door::new(Arc::new(One));
    let server = serve(Site {
        address: "127.0.0.1:0".to_string(),
        url: url.map(str::to_string),
        door: door.clone(),
        daemon,
        sign_on: Some(Arc::new(Company)),
        provisioned: Some(Provisioned {
            token: "dir-token".to_string(),
            directory: Arc::new(Nobody),
        }),
        noted: Box::new(|_, _| {}),
        board: None,
    });
    (server.unwrap(), door)
}

fn asked(server: &Server, head: &str, body: &str) -> String {
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    write!(
        socket,
        "{head}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    let _ = socket.read_to_string(&mut answer);
    answer
}

fn entering(host: &str, origin: &str) -> String {
    format!("POST /api/enter HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{origin}")
}

fn cookie(answer: &str) -> String {
    let line = answer
        .lines()
        .find(|line| line.starts_with("Set-Cookie: "))
        .unwrap();
    line["Set-Cookie: ".len()..]
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

const ANA: &str = r#"{"key":"ana-key"}"#;

#[test]
fn the_page_is_guarded_and_only_under_the_names_of_this_server() {
    let (server, _) = site(Some("https://agents.acme.com"), 1);
    let page = asked(&server, "GET / HTTP/1.1\r\nHost: localhost", "");
    assert!(
        page.starts_with("HTTP/1.1 200") && page.contains(POLICY),
        "{page}"
    );
    let public = asked(
        &server,
        "GET /own/app.js HTTP/1.1\r\nHost: agents.acme.com",
        "",
    );
    assert!(public.starts_with("HTTP/1.1 200"));
    for host in ["evil.example", "agents.acme.com.evil.example", ""] {
        let refused = asked(&server, &format!("GET / HTTP/1.1\r\nHost: {host}"), "");
        assert!(refused.starts_with("HTTP/1.1 403"), "{host}: {refused}");
    }
    let missing = asked(&server, "GET /../secret HTTP/1.1\r\nHost: localhost", "");
    assert!(missing.starts_with("HTTP/1.1 404"));
    server.stop();
}

#[test]
fn entering_takes_a_right_key_from_the_page_itself_and_gives_a_cookie_scripts_cannot_read() {
    let (server, _) = site(Some("https://agents.acme.com"), 1);
    let host = "agents.acme.com";
    let wrong = asked(&server, &entering(host, host), r#"{"key":"x"}"#);
    assert!(wrong.starts_with("HTTP/1.1 401") && !wrong.contains("Set-Cookie"));
    let foreign = asked(&server, &entering(host, "evil.example"), ANA);
    assert!(foreign.starts_with("HTTP/1.1 403"));
    let right = asked(&server, &entering(host, host), ANA);
    assert!(right.contains("HttpOnly; SameSite=Strict") && right.contains("; Secure"));
    let me = |cookie: &str| {
        let head = format!("GET /api/me HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}");
        asked(&server, &head, "")
    };
    let cookie = cookie(&right);
    let known = me(&cookie);
    assert!(
        known.contains(r#""name":"ana""#) && known.contains(r#""drive":false"#),
        "{known}"
    );
    assert!(me("entry=guess").contains(r#""name":null"#));
    let leaving = format!(
        "POST /api/leave HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nCookie: {cookie}"
    );
    assert!(asked(&server, &leaving, "").starts_with("HTTP/1.1 200"));
    assert!(me(&cookie).contains(r#""name":null"#));
    server.stop();
}

#[test]
fn the_live_connection_reaches_the_daemon_as_the_person_who_entered() {
    let daemon = TcpListener::bind("127.0.0.1:0").unwrap();
    let (server, door) = site(None, daemon.local_addr().unwrap().port());
    let host = format!("127.0.0.1:{}", server.port);
    let entry = cookie(&asked(&server, &entering(&host, &host), ANA));
    let heard = thread::spawn(move || {
        let (mut socket, _) = daemon.accept().unwrap();
        let mut lines = BufReader::new(socket.try_clone().unwrap()).lines();
        let hello = lines.next().unwrap().unwrap();
        writeln!(socket, r#"{{"type":"sessions"}}"#).unwrap();
        (hello, lines.next().unwrap().unwrap())
    });
    let upgrade = |cookie: &str, origin: &str| {
        let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        write!(socket, "GET /api/live HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{origin}\r\nCookie: {cookie}\r\nUpgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n").unwrap();
        let mut reader = BufReader::new(socket.try_clone().unwrap());
        let mut first = String::new();
        reader.read_line(&mut first).unwrap();
        (socket, reader, first)
    };
    assert!(upgrade("entry=guess", &host).2.contains("401"));
    assert!(upgrade(&entry, "evil.example").2.contains("403"));
    let (mut socket, mut reader, first) = upgrade(&entry, &host);
    assert!(first.contains("101"), "{first}");
    let mut line = String::new();
    while line != "\r\n" {
        line.clear();
        reader.read_line(&mut line).unwrap();
    }
    assert_eq!(
        ws::read_text(&mut reader).unwrap().unwrap(),
        r#"{"type":"sessions"}"#
    );
    ws::write_masked(
        &mut socket,
        "{\"type\":\"open\"}\n{\"type\":\"stop\"}",
        [1, 2, 3, 4],
    )
    .unwrap();
    let (hello, said) = heard.join().unwrap();
    assert_eq!(said, r#"{"type":"open"} {"type":"stop"}"#);
    let hello = json::parse(&hello).unwrap();
    assert_eq!(hello.get("type").unwrap().as_str(), Some("phone"));
    let pass = hello.get("key").unwrap().as_str().unwrap();
    assert_eq!(door.identify(pass).unwrap().name, "ana");
    assert_eq!(door.identify(pass), None);
    server.stop();
}

#[test]
fn a_company_sign_in_ends_in_the_same_browser_it_began_in() {
    let (server, _) = site(Some("https://agents.acme.com"), 1);
    let get = |path: &str, cookie: &str| {
        let head = format!("GET {path} HTTP/1.1\r\nHost: agents.acme.com\r\nCookie: {cookie}");
        asked(&server, &head, "")
    };
    let begun = get("/api/sso", "");
    assert!(begun.starts_with("HTTP/1.1 302"));
    assert!(begun.contains("Location: https://id.acme.com/auth?state=st"));
    assert!(begun.contains("sign=st; Path=/api/sso; HttpOnly; SameSite=Lax"));
    let forged = get("/api/sso/back?state=st&code=a%20b", "");
    assert!(forged.starts_with("HTTP/1.1 403") && !forged.contains("entry="));
    let refused = get("/api/sso/back?state=st&code=x", "sign=st");
    assert!(refused.starts_with("HTTP/1.1 403") && refused.contains("&lt;b&gt;no group"));
    let done = get("/api/sso/back?state=st&code=a%20b", "sign=st");
    assert!(done.starts_with("HTTP/1.1 200"), "{done}");
    let entry = done.lines().find(|line| line.contains("entry=")).unwrap();
    let entry = entry["Set-Cookie: ".len()..].split(';').next().unwrap();
    assert!(get("/api/me", entry).contains(r#""name":"bia@acme.com""#));
    server.stop();
}

#[test]
fn only_the_directory_s_own_token_reaches_the_people() {
    let (server, _) = site(None, 1);
    let post = |token: &str| {
        let head = format!(
            "POST /scim/v2/Users HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}"
        );
        asked(&server, &head, r#"{"userName":"ana"}"#)
    };
    for wrong in ["", "dir-toke", "dir-token2"] {
        assert!(post(wrong).starts_with("HTTP/1.1 401"), "{wrong}");
    }
    let made = post("dir-token");
    assert!(made.starts_with("HTTP/1.1 201") && made.contains("application/scim+json"));
    server.stop();
}
