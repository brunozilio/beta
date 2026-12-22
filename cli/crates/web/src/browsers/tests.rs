use super::{Browsers, Reaching};
use crate::board::tests::{asked, entered, site_with};
use access::Principal;
use httpd::{Request, Responder, Server};
use json::Value;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Told(Mutex<Vec<String>>);

impl Told {
    fn note(&self, text: String) {
        self.0.lock().unwrap().push(text);
    }
}

impl Browsers for Told {
    fn seen(&self, person: &Principal) -> Result<Value, String> {
        Ok(Value::String(person.id.clone()))
    }

    fn packed(&self, person: &Principal, origin: &str) -> Result<Vec<u8>, String> {
        self.note(format!("packed {} {origin}", person.id));
        Ok(b"PK".to_vec())
    }

    fn pause(&self, person: &Principal, off: bool) -> Result<(), String> {
        self.note(format!("pause {} {off}", person.id));
        Ok(())
    }

    fn relay(&self, path: &str, _: &Request, responder: &mut Responder) -> Result<(), String> {
        self.note(format!("relay {path}"));
        responder.text(200, "relayed")
    }
}

fn site() -> (Server, Arc<Told>) {
    let told = Arc::new(Told::default());
    (site_with(None, Some(told.clone() as Reaching)), told)
}

fn sent(server: &Server, line: &str, cookie: &str, origin: &str) -> String {
    let head = format!("{line} HTTP/1.1\r\nCookie: {cookie}\r\nOrigin: {origin}");
    asked(server, &head, "")
}

const OURS: &str = "http://localhost";

#[test]
fn each_person_installs_and_pauses_only_their_own_browser() {
    let (server, told) = site();
    let ana = entered(&server, "ana");
    assert!(sent(&server, "GET /api/browser", &ana, OURS).ends_with("\"ana\""));
    let zip = sent(&server, "POST /api/browser/extension", &ana, OURS);
    assert!(zip.contains("application/zip") && zip.ends_with("PK"));
    let bia = entered(&server, "bia");
    sent(&server, "POST /api/browser/disconnect", &bia, OURS);
    sent(&server, "POST /api/browser/reconnect", &bia, OURS);
    let heard = told.0.lock().unwrap().clone();
    assert_eq!(
        heard,
        [
            "packed ana http://localhost",
            "pause bia true",
            "pause bia false"
        ]
    );
    server.stop();
}

#[test]
fn an_extension_is_never_handed_to_a_stranger_or_to_another_page() {
    let (server, told) = site();
    let ana = entered(&server, "ana");
    let line = "POST /api/browser/extension";
    assert!(sent(&server, line, "", OURS).starts_with("HTTP/1.1 401"));
    let elsewhere = sent(&server, line, &ana, "https://evil.test");
    assert!(elsewhere.starts_with("HTTP/1.1 401"));
    let read = sent(&server, "GET /api/browser/extension", &ana, OURS);
    assert!(read.starts_with("HTTP/1.1 405"));
    assert!(told.0.lock().unwrap().is_empty());
    server.stop();
}

#[test]
fn an_extension_reaches_its_socket_without_a_cookie() {
    let (server, told) = site();
    let line = "GET /api/browser/own/tag/socket";
    let answer = sent(&server, line, "", "chrome-extension://abc");
    assert!(answer.ends_with("relayed"));
    assert_eq!(*told.0.lock().unwrap(), ["relay own/tag/socket"]);
    server.stop();
}
