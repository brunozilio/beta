use super::{POLICY, Site, serve};
use crate::directory::Provisioned;
use crate::door::Door;
use access::{Admitted, Begun, Identity, Principal, Role, SignOn};
use httpd::Server;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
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

    fn mark(&self, credential: &str) -> Option<String> {
        self.identify(credential)
            .map(|_| format!("mark of {credential}"))
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark.strip_prefix("mark of ")?)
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
    fn begin(&self, _: Option<std::net::IpAddr>) -> Result<Begun, String> {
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

fn site(url: Option<&str>) -> Server {
    site_with(url, Door::new(Arc::new(One)))
}

fn site_with(url: Option<&str>, door: Door) -> Server {
    let server = serve(Site {
        browsers: None,
        address: "127.0.0.1:0".to_string(),
        url: url.map(str::to_string),
        door,
        private: false,
        sign_on: Some(Arc::new(Company)),
        provisioned: Some(Provisioned {
            token: "dir-token".to_string(),
            directory: Arc::new(Nobody),
        }),
        noted: Box::new(|_, _| {}),
        board: None,
        terminals: None,
    });
    server.unwrap()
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
    format!("POST /api/enter HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}")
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
    let server = site(Some("https://agents.acme.com"));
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
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    write!(
        socket,
        "GET /own/logo.png HTTP/1.1\r\nHost: localhost\r\n\r\n"
    )
    .unwrap();
    let mut logo = Vec::new();
    socket.read_to_end(&mut logo).unwrap();
    assert!(logo.windows(8).any(|eight| eight == b"\x89PNG\r\n\x1a\n"));
    let missing = asked(&server, "GET /../secret HTTP/1.1\r\nHost: localhost", "");
    assert!(missing.starts_with("HTTP/1.1 404"));
    server.stop();
}

#[test]
fn entering_takes_a_right_key_from_the_page_itself_and_gives_a_cookie_scripts_cannot_read() {
    let server = site(Some("https://agents.acme.com"));
    let host = "agents.acme.com";
    let wrong = asked(
        &server,
        &entering(host, "https://agents.acme.com"),
        r#"{"key":"x"}"#,
    );
    assert!(wrong.starts_with("HTTP/1.1 401") && !wrong.contains("Set-Cookie"));
    let foreign = asked(&server, &entering(host, "https://evil.example"), ANA);
    assert!(foreign.starts_with("HTTP/1.1 403"));
    let plain = asked(&server, &entering(host, "http://agents.acme.com"), ANA);
    assert!(plain.starts_with("HTTP/1.1 403"), "{plain}");
    let right = asked(&server, &entering(host, "https://agents.acme.com"), ANA);
    assert!(right.contains("HttpOnly; SameSite=Strict") && right.contains("; Secure"));
    let me = |cookie: &str| {
        let head = format!("GET /api/me HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}");
        asked(&server, &head, "")
    };
    let cookie = cookie(&right);
    let known = me(&cookie);
    assert!(
        known.contains(r#""name":"ana""#) && known.contains(r#""approve":false"#),
        "{known}"
    );
    assert!(me("entry=guess").contains(r#""name":null"#));
    let leaving = format!(
        "POST /api/leave HTTP/1.1\r\nHost: {host}\r\nOrigin: https://{host}\r\nCookie: {cookie}"
    );
    assert!(asked(&server, &leaving, "").starts_with("HTTP/1.1 200"));
    assert!(me(&cookie).contains(r#""name":null"#));
    server.stop();
}

#[test]
fn a_company_sign_in_ends_in_the_same_browser_it_began_in() {
    let server = site(Some("https://agents.acme.com"));
    let get = |path: &str, cookie: &str| {
        let head = format!("GET {path} HTTP/1.1\r\nHost: agents.acme.com\r\nCookie: {cookie}");
        asked(&server, &head, "")
    };
    let begun = get("/api/sso", "");
    assert!(begun.starts_with("HTTP/1.1 302"));
    assert!(begun.contains("Location: https://id.acme.com/auth?state=st"));
    assert!(begun.contains("sign=st; Path=/api/sso; HttpOnly; Max-Age=600; SameSite=Lax"));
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
    let server = site(None);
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

#[test]
fn a_link_s_code_opens_only_a_one_time_code_never_someone_s_key() {
    let door = Door::new(Arc::new(One));
    let server = site_with(None, door.clone());
    let host = "localhost";
    let sent = |body: &str| asked(&server, &entering(host, "http://localhost"), body);
    assert!(sent(r#"{"code":"ana-key"}"#).starts_with("HTTP/1.1 401"));
    let code = door.code(Principal::owner()).unwrap();
    assert!(sent(&format!(r#"{{"key":"{code}"}}"#)).starts_with("HTTP/1.1 401"));
    let opened = sent(&format!(r#"{{"code":"{code}"}}"#));
    assert!(opened.starts_with("HTTP/1.1 200"), "{opened}");
    assert!(sent(&format!(r#"{{"code":"{code}"}}"#)).starts_with("HTTP/1.1 401"));
    assert!(sent(ANA).starts_with("HTTP/1.1 200"));
    server.stop();
}

#[test]
fn the_sign_in_takes_the_board_s_theme_before_it_paints() {
    let server = site(None);
    for page in ["/", "/own/account"] {
        let shown = asked(
            &server,
            &format!("GET {page} HTTP/1.1\r\nHost: localhost"),
            "",
        );
        let theme = shown.find("/own/theme.js").unwrap();
        assert!(theme < shown.find("/own/style.css").unwrap(), "{page}");
    }
    let place = asked(&server, "GET /own/place.js HTTP/1.1\r\nHost: localhost", "");
    assert!(place.starts_with("HTTP/1.1 200"));
    let script = asked(&server, "GET /own/theme.js HTTP/1.1\r\nHost: localhost", "");
    assert!(script.starts_with("HTTP/1.1 200") && script.contains("board.theme"));
}
