use crate::door::Door;
use crate::site::tests::{asked, cookie, entering, posting, site_with};
use access::{Identity, Principal, Role};
use httpd::Server;
use std::sync::{Arc, Mutex};

const HERE: &str = "http://localhost";
const ANA: &str = r#"{"name":"ana","password":"first one"}"#;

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

fn inside(server: &Server, cookie: &str) -> bool {
    let head = format!("GET /api/me HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie}");
    asked(server, &head, "").contains(r#""name":"ana""#)
}

#[test]
fn a_password_changes_with_the_current_one_and_ends_every_other_device() {
    let server = served();
    let enter = |body: &str| asked(&server, &entering("localhost", HERE), body);
    let (here, there) = (cookie(&enter(ANA)), cookie(&enter(ANA)));
    let change = |origin: &str, cookie: &str, body: &str| {
        asked(&server, &posting("/api/me/password", origin, cookie), body)
    };
    assert!(inside(&server, &here) && inside(&server, &there));
    let right = r#"{"current":"first one","password":"second one"}"#;
    assert!(change("http://localhost:81", &here, right).starts_with("HTTP/1.1 403"));
    assert!(change(HERE, "entry=none", right).starts_with("HTTP/1.1 401"));
    let wrong = r#"{"current":"no","password":"second one"}"#;
    assert!(change(HERE, &here, wrong).starts_with("HTTP/1.1 403"));
    let short = r#"{"current":"first one","password":"abc"}"#;
    assert!(change(HERE, &here, short).starts_with("HTTP/1.1 400"));
    let changed = change(HERE, &here, right);
    assert!(changed.starts_with("HTTP/1.1 200"), "{changed}");
    assert!(inside(&server, &cookie(&changed)));
    for old in [&here, &there] {
        assert!(!inside(&server, old));
    }
    assert!(enter(ANA).starts_with("HTTP/1.1 401"));
    server.stop();
}
