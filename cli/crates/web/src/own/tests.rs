use super::device;
use crate::door::Door;
use crate::site::tests::{asked, cookie, entering, posting, site_with};
use access::{Identity, Principal, Role};
use httpd::Server;
use std::sync::{Arc, Mutex};

const HERE: &str = "http://localhost";
const ANA: &str = r#"{"name":"ana","password":"first one"}"#;
const FIREFOX: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";

struct Own(Mutex<String>);

impl Identity for Own {
    fn identify(&self, credential: &str) -> Option<Principal> {
        (credential == *self.0.lock().unwrap()).then(|| Principal {
            id: "ana".to_string(),
            name: "ana".to_string(),
            role: Role::Viewer,
        })
    }

    fn mark(&self, credential: &str) -> Option<String> {
        Some(credential.to_string())
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark)
    }

    fn known(&self, _: &str) -> Option<Principal> {
        let kept = self.0.lock().unwrap().clone();
        self.identify(&kept)
    }

    fn renew(&self, _: &str, password: &str) -> Result<(), String> {
        if password.len() < 5 {
            return Err("too short".to_string());
        }
        *self.0.lock().unwrap() = password.to_string();
        Ok(())
    }

    fn signed(&self, _: &str, password: &str) -> Option<String> {
        self.identify(password).map(|_| password.to_string())
    }
}

fn served() -> Server {
    site_with(
        None,
        Door::new(Arc::new(Own(Mutex::new("first one".to_string())))),
    )
}

fn from(agent: &str) -> String {
    format!("{}\r\nUser-Agent: {agent}", entering("localhost", HERE))
}

fn listed(server: &Server, cookie: &str) -> String {
    let head = format!("GET /api/me/devices HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie}");
    asked(server, &head, "")
}

#[test]
fn a_device_is_named_by_its_browser_and_system_and_never_by_its_whole_agent() {
    let chrome = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36";
    let safari = "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Mobile/15E148 Safari/604.1";
    assert_eq!(device(chrome), "Chrome, macOS");
    assert_eq!(device(safari), "Safari, iPhone");
    assert_eq!(device(FIREFOX), "Firefox, Windows");
    assert_eq!(device("curl/8.7.1 <script>"), "Unknown device");
}

#[test]
fn a_person_sees_their_devices_and_signs_one_out() {
    let server = served();
    let here = cookie(&asked(&server, &from("Chrome/150 Mac OS X"), ANA));
    let there = cookie(&asked(&server, &from(FIREFOX), ANA));
    let told = listed(&server, &here);
    assert!(told.contains(r#""name":"Chrome, macOS""#) && told.contains(r#""here":true"#));
    let rest = told.split(r#""here":true"#).nth(1).unwrap();
    assert!(rest.contains("Firefox, Windows"), "{told}");
    let id = rest
        .split(r#""id":""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let end = |cookie: &str, id: &str| {
        let head = posting("/api/leave/device", HERE, cookie);
        asked(&server, &head, &format!(r#"{{"id":"{id}"}}"#))
    };
    assert!(end(&here, "").starts_with("HTTP/1.1 404"));
    assert!(!end(&here, id).contains("Firefox"));
    assert!(listed(&server, &there).starts_with("HTTP/1.1 401"));
    assert!(listed(&server, &here).contains("Chrome"));
    server.stop();
}

#[test]
fn a_password_changes_with_the_current_one_and_ends_every_other_device() {
    let server = served();
    let enter = |body: &str| asked(&server, &from(FIREFOX), body);
    let (here, there) = (cookie(&enter(ANA)), cookie(&enter(ANA)));
    let change = |origin: &str, cookie: &str, body: &str| {
        asked(&server, &posting("/api/me/password", origin, cookie), body)
    };
    let right = r#"{"current":"first one","password":"second one"}"#;
    assert!(change("http://localhost:81", &here, right).starts_with("HTTP/1.1 403"));
    assert!(change(HERE, "entry=none", right).starts_with("HTTP/1.1 401"));
    let wrong = r#"{"current":"no","password":"second one"}"#;
    assert!(change(HERE, &here, wrong).starts_with("HTTP/1.1 403"));
    let short = r#"{"current":"first one","password":"abc"}"#;
    assert!(change(HERE, &here, short).starts_with("HTTP/1.1 400"));
    let changed = change(HERE, &here, right);
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    assert!(listed(&server, &cookie(&changed)).starts_with("HTTP/1.1 200"));
    for old in [&here, &there] {
        assert!(listed(&server, old).starts_with("HTTP/1.1 401"));
    }
    assert!(enter(ANA).starts_with("HTTP/1.1 401"));
    server.stop();
}
