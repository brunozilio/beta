use super::Crew;
use crate::board::tests::{asked, board, crewed, entered};
use access::Principal;
use httpd::Server;
use json::Value;
use std::sync::Arc;

struct Echo;

impl Crew for Echo {
    fn answer(
        &self,
        what: &str,
        (person, link): (&Principal, &str),
        asked: &Value,
        bytes: &[u8],
    ) -> (u16, Value) {
        let bytes = String::from_utf8_lossy(bytes);
        let told = format!(
            "{what} {} {} {} {bytes}",
            person.name,
            link.len(),
            asked.to_json()
        );
        (200, Value::String(told))
    }
}

fn key(server: &Server, name: &str) -> String {
    let cookie = entered(server, name);
    let head = format!("POST /api/keys HTTP/1.1\r\nOrigin: http://localhost\r\nCookie: {cookie}");
    let made = asked(server, &head, r#"{"name":"W"}"#);
    let told = json::parse(made.split_once("\r\n\r\n").unwrap().1).unwrap();
    told.get("key").and_then(Value::as_str).unwrap().to_string()
}

fn sent(server: &Server, (key, path): (&str, &str), body: &str) -> String {
    let head = format!("POST /api/worker/{path} HTTP/1.1\r\nAuthorization: Bearer {key}");
    asked(server, &head, body)
}

#[test]
fn an_administrator_s_key_speaks_as_a_worker_and_nobody_else_s_does() {
    let server = crewed(Some(board()), None, Some(Arc::new(Echo)));
    let ana = key(&server, "ana");
    let next = sent(&server, (&ana, "next"), r#"{"id":"w"}"#);
    assert!(next.contains(r#"next ana 64 {\"id\":\"w\"}"#), "{next}");
    let out = sent(&server, (&ana, "out?run=7&from=12"), "printed");
    assert!(
        out.contains(r#"{\"run\":\"7\",\"from\":12} printed"#),
        "{out}"
    );
    let bia = key(&server, "bia");
    assert!(sent(&server, (&bia, "next"), "{}").starts_with("HTTP/1.1 403"));
    assert!(sent(&server, ("", "next"), "{}").starts_with("HTTP/1.1 401"));
    server.stop();
}
